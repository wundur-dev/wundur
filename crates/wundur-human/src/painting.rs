//! Skin painted by hand, as in a comic or an animated film: what an artist would lay on a face
//! with a brush, each part of it by a slider of its own.
//!
//! The strokes are drawn on the head's half of the picture ([`crate::sheet`]), in thousandths of
//! it, on the right of the face and mirrored. They lie on the mesh, so they go wherever the
//! sliders and handles take the lids, the nose and the lips. Shade from the brows and the hair is
//! worked out from where those are. Nothing is lit from one side.

use std::sync::{Arc, Mutex, OnceLock};

use wundur_render::glam::{Vec2, Vec3};

use crate::brows;
use crate::data::Body;
use crate::doc::Settings;
use crate::hairdo::smooth;
use crate::paint;
use crate::sheet::{self, N};
use crate::wear::Under;

/// What a stroke does to the skin under it, as what it adds to the logarithm of red, green and
/// blue. Skin keeps its own colour, however light or dark it is; shade goes deeper and warmer.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Shade,
    /// A drawn line: shade so deep that it goes to a red brown.
    Line,
    Light,
    /// Blood near the surface.
    Rosy,
    Golden,
    /// The colour of lips, in their own shade.
    Lip,
    /// Drawn over the skin, almost black.
    Ink,
    /// Nothing by itself: how deep the shade is that is hatched.
    Hatch,
}

impl Kind {
    fn adds(self) -> [f32; 3] {
        match self {
            Kind::Shade => [-0.73, -0.96, -1.26],
            Kind::Line => [-0.62, -1.0, -1.4],
            Kind::Light => [0.2, 0.29, 0.45],
            Kind::Rosy => [0.05, -0.2, -0.24],
            Kind::Golden => [0.12, 0.09, -0.16],
            Kind::Lip => [-0.58, -0.84, -0.9],
            Kind::Ink | Kind::Hatch => [0.0; 3],
        }
    }
}

/// The parts of the painting, each a slider.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
enum Part {
    Lids,
    Crease,
    Lash,
    UnderEye,
    NoseLight,
    NoseShade,
    Nostrils,
    Lips,
    UpperLip,
    LipLight,
    LipLine,
    LipShadow,
    Rosy,
    Golden,
    BrowShade,
    HairShade,
    CheekShade,
    JawShade,
    Brush,
    Body,
    /// Abs, in a painted style; lit ones are in the skin's relief.
    Abs,
    /// Patches of another skin colour, with edges.
    Patches,
    /// Small ones drawn here and there on the face.
    Marks,
    /// Ink lines where an artist would put them inside the outline.
    Lines,
    /// Strokes side by side where it is dark.
    Hatch,
    /// The upper lid's edge as one thick line.
    Lid,
    /// The same, plain: no wing, and thinner.
    PlainLid,
    /// Age, in a few lines.
    Age,
}

/// Their sliders, in the same order.
pub const SLIDERS: [&str; 28] = [
    "paint_lids", "paint_crease", "paint_lash", "paint_under_eye", "paint_nose_light", "paint_nose_shade", "paint_nostrils", "paint_lips", "paint_upper_lip", "paint_lip_light", "paint_lip_line", "paint_lip_shadow",
    "paint_rosy", "paint_golden", "paint_brow_shade", "paint_hair_shade", "paint_cheek_shade", "paint_jaw_shade", "paint_brush", "paint_body", "abs", "paint_patches", "paint_marks", "paint_lines", "paint_hatch", "toon_lashes", "toon_lid", "toon_lines",
];

/// How much of each there is.
pub type Amounts = [f32; SLIDERS.len()];

pub fn amounts(s: &Settings) -> Amounts {
    // Abs are as defined as they are, and painted as much as the skin is.
    SLIDERS.map(|id| match id {
        "abs" => s.of(id) * s.of("painted"),
        // A man's line is plain.
        "toon_lashes" => s.of(id) * (1.0 - s.of("masculine")),
        "toon_lid" => s.of(id).max(s.of("toon_lashes") * s.of("masculine")),
        // (None where wrinkles are lines of their own: those are inked instead.)
        "toon_lines" => s.of(id) * s.lined() * f32::from(s.of("natural_age") == 0.0),
        // Sockets are dark round tired eyes.
        "paint_brow_shade" | "paint_lids" => (s.of(id) * s.of("paint_all")).max(s.of("toon_flat") * 1.4 * (s.of("tired") - 0.3).max(0.0)),
        // Skin of one colour shows no hollow by itself: hollow cheeks and tired eyes are drawn.
        "paint_cheek_shade" => (s.of(id) * s.of("paint_all")).max(s.of("toon_flat") * 1.8 * (-s.of("cheek_hollow")).max(0.0)),
        "paint_under_eye" => (s.of(id) * s.of("paint_all")).max(s.of("toon_flat") * 1.2 * s.of("tired")),
        // It fills all there is between our lips, which are apart in the picture. Google's touch, and have it
        // from their own edges (`wundur-gnm`).
        "paint_lip_line" if s.is_googles() => 0.0,
        _ => s.of(id) * s.of("paint_all"),
    })
}

/// How the painting is done, beside how much of it there is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hand {
    /// From soft shade to shapes with an edge, as ink and flat colour have them.
    crisp: f32,
    /// Which patches and marks a character has.
    pattern: u32,
}

impl Hand {
    pub fn of(s: &Settings) -> Hand {
        let much = amounts(s);
        let own = [Part::Patches, Part::Marks].iter().any(|p| much[*p as usize] > 0.0);
        // Neither makes a difference where there is nothing it is about.
        Hand { crisp: if much.iter().any(|k| *k > 0.0) { s.of("paint_crisp") } else { 0.0 }, pattern: if own { (s.of("paint_pattern") * 100.0).round() as u32 } else { 0 } }
    }
}

/// A brush drawn along a line: places on it, each with how wide the brush is there on either
/// side; how far past that it fades out; and how strong it is.
struct Stroke {
    part: Part,
    kind: Kind,
    line: &'static [[f32; 3]],
    soft: f32,
    much: f32,
}

const fn stroke(part: Part, kind: Kind, much: f32, soft: f32, line: &'static [[f32; 3]]) -> Stroke {
    Stroke { part, kind, line, soft, much }
}

#[rustfmt::skip]
const STROKES: &[Stroke] = &[
    // Dark over the crease, deepest between the eye and the nose; the lid itself catches light.
    stroke(Part::Lids, Kind::Shade, 0.5, 13.0, &[[396.0, 471.0, 1.0], [414.0, 466.0, 3.0], [434.0, 465.0, 5.0], [448.0, 474.0, 6.0], [454.0, 490.0, 5.0]]),
    stroke(Part::Lids, Kind::Shade, 0.38, 18.0, &[[436.0, 456.0, 4.0], [454.0, 464.0, 8.0], [462.0, 482.0, 8.0], [463.0, 504.0, 5.0]]),
    stroke(Part::Lids, Kind::Shade, 0.2, 14.0, &[[352.0, 487.0, 0.5], [370.0, 483.0, 2.0], [388.0, 478.0, 3.0]]),
    stroke(Part::Lids, Kind::Light, 0.5, 3.0, &[[402.0, 482.5, 0.4], [416.0, 480.5, 1.5], [431.0, 482.0, 0.6]]),
    // The crease.
    stroke(Part::Crease, Kind::Line, 1.35, 2.0, &[[368.0, 487.5, 0.0], [382.0, 481.5, 0.7], [397.0, 476.5, 1.1], [415.0, 474.2, 1.3], [430.0, 476.0, 1.1], [439.0, 482.0, 0.7], [443.0, 490.0, 0.0]]),
    // The lashes: a wing at the outer corner, and into the inner one.
    stroke(Part::Lash, Kind::Ink, 1.25, 1.5, &[[358.0, 485.5, 0.0], [369.0, 488.0, 1.0], [381.0, 490.5, 2.8], [394.0, 491.8, 5.2], [408.0, 491.0, 6.2], [422.0, 491.2, 6.0], [432.0, 493.8, 4.2], [439.0, 499.0, 1.2], [444.0, 504.0, 0.2]]),
    // A cartoon's: as thick as a finger is to a hand, and up into a wing.
    stroke(Part::Lid, Kind::Ink, 1.3, 1.5, &[[366.0, 484.0, 0.0], [372.0, 486.5, 2.2], [380.0, 488.5, 5.6], [393.0, 488.5, 8.8], [408.0, 487.5, 9.8], [422.0, 488.0, 9.0], [433.0, 491.5, 6.4], [440.0, 498.0, 2.2], [445.0, 504.0, 0.2]]),
    stroke(Part::PlainLid, Kind::Ink, 1.2, 1.3, &[[378.0, 489.7, 0.0], [385.0, 490.4, 1.4], [394.0, 490.0, 3.0], [408.0, 489.2, 4.8], [422.0, 489.6, 4.2], [433.0, 493.0, 2.4], [440.0, 499.5, 0.2]]),
    // Age as a cartoon has it: from the nose to beside the mouth, under the eyes and over
    // the forehead.
    stroke(Part::Age, Kind::Line, 2.3, 1.8, &[[420.0, 606.0, 0.0], [398.0, 632.0, 2.4], [384.0, 664.0, 2.4], [380.0, 698.0, 0.0]]),
    stroke(Part::Age, Kind::Line, 1.9, 1.5, &[[382.0, 512.0, 0.0], [396.0, 524.0, 1.6], [413.0, 529.0, 2.2], [430.0, 526.0, 1.5], [444.0, 516.0, 0.0]]),
    stroke(Part::Age, Kind::Line, 1.8, 1.6, &[[412.0, 402.0, 0.0], [450.0, 398.0, 1.7], [480.0, 401.0, 2.0], [500.0, 402.5, 2.0]]),
    stroke(Part::Age, Kind::Line, 1.6, 1.6, &[[430.0, 371.0, 0.0], [462.0, 369.0, 1.5], [484.0, 371.5, 1.8], [500.0, 373.0, 1.8]]),
    // Under the eye: the rim, a soft shade, a thin fold, and light under that.
    stroke(Part::UnderEye, Kind::Line, 0.5, 2.4, &[[391.0, 500.0, 0.3], [402.0, 503.0, 0.8], [418.0, 503.5, 0.8], [434.0, 502.5, 0.3]]),
    stroke(Part::UnderEye, Kind::Shade, 0.17, 9.0, &[[384.0, 506.0, 1.0], [396.0, 514.0, 3.0], [412.0, 517.0, 3.5], [430.0, 514.0, 2.5], [444.0, 507.0, 0.5]]),
    stroke(Part::UnderEye, Kind::Line, 0.24, 3.0, &[[386.0, 517.0, 0.0], [397.0, 523.0, 0.6], [412.0, 525.5, 0.8], [428.0, 522.5, 0.6], [442.0, 514.0, 0.0]]),
    stroke(Part::UnderEye, Kind::Light, 0.5, 7.0, &[[400.0, 534.0, 0.5], [420.0, 534.0, 1.5], [436.0, 527.0, 1.5], [447.0, 514.0, 0.8]]),
    // The nose: light down it and on its tip, shade down its sides.
    stroke(Part::NoseLight, Kind::Light, 0.95, 10.0, &[[500.0, 490.0, 0.0], [500.0, 512.0, 1.6], [500.0, 536.0, 1.6], [500.0, 562.0, 0.4]]),
    stroke(Part::NoseLight, Kind::Light, 0.34, 32.0, &[[500.0, 570.0, 0.0], [500.0, 580.0, 0.0]]),
    stroke(Part::NoseLight, Kind::Light, 0.6, 6.0, &[[495.0, 580.0, 0.4], [497.0, 581.0, 0.6]]),
    stroke(Part::NoseLight, Kind::Light, 0.4, 6.0, &[[475.0, 580.0, 1.5], [479.0, 582.0, 1.5]]),
    stroke(Part::NoseShade, Kind::Shade, 0.17, 17.0, &[[468.0, 502.0, 4.0], [472.0, 526.0, 5.0], [471.0, 550.0, 5.0], [474.0, 568.0, 3.0]]),
    stroke(Part::NoseShade, Kind::Shade, 0.3, 9.0, &[[484.0, 571.0, 0.5], [486.0, 584.0, 1.0]]),
    stroke(Part::NoseShade, Kind::Shade, 0.5, 8.0, &[[485.0, 603.0, 3.0], [493.0, 603.0, 5.0], [500.0, 604.0, 6.0]]),
    stroke(Part::NoseShade, Kind::Shade, 0.36, 9.0, &[[500.0, 610.0, 8.0], [500.0, 631.0, 3.5]]),
    // Its wings and nostrils.
    stroke(Part::Nostrils, Kind::Line, 2.3, 3.4, &[[474.0, 598.0, 2.0], [480.0, 596.5, 5.0], [486.0, 595.0, 3.0]]),
    stroke(Part::Nostrils, Kind::Shade, 0.6, 7.0, &[[473.0, 603.0, 1.0], [482.0, 602.0, 3.0]]),
    stroke(Part::Nostrils, Kind::Line, 0.72, 3.0, &[[472.0, 575.0, 0.0], [464.0, 580.0, 0.7], [460.5, 588.0, 1.2], [462.0, 595.0, 1.0], [464.0, 600.0, 0.0]]),
    stroke(Part::Nostrils, Kind::Shade, 0.5, 8.0, &[[466.0, 582.0, 1.0], [466.0, 596.0, 2.0]]),
    // Both lips' colour, then the upper as deep as it is in shade.
    stroke(Part::Lips, Kind::Rosy, 0.75, 2.6, &[[446.0, 668.5, 0.3], [456.0, 664.5, 3.5], [466.0, 660.5, 6.5], [476.0, 657.0, 9.5], [487.0, 655.0, 11.0], [500.0, 656.0, 9.5]]),
    stroke(Part::Lips, Kind::Rosy, 0.78, 2.6, &[[448.0, 676.0, 0.5], [457.0, 683.0, 4.0], [468.0, 688.5, 8.0], [480.0, 692.5, 11.0], [500.0, 694.0, 12.5]]),
    stroke(Part::Lips, Kind::Shade, 0.2, 2.6, &[[448.0, 676.0, 0.5], [457.0, 683.0, 4.0], [468.0, 688.5, 8.0], [480.0, 692.5, 11.0], [500.0, 694.0, 12.5]]),
    stroke(Part::UpperLip, Kind::Lip, 0.8, 2.6, &[[446.0, 668.5, 0.3], [456.0, 664.5, 3.5], [466.0, 660.5, 6.5], [476.0, 657.0, 9.5], [487.0, 655.0, 11.0], [500.0, 656.0, 9.5]]),
    stroke(Part::UpperLip, Kind::Lip, 0.45, 5.0, &[[454.0, 668.0, 2.0], [472.0, 664.0, 3.5], [500.0, 663.0, 4.0]]),
    // Light on the lower one, and along the edge of the upper.
    stroke(Part::LipLight, Kind::Light, 1.15, 4.0, &[[486.0, 695.0, 1.0], [492.0, 696.0, 1.6]]),
    stroke(Part::LipLight, Kind::Light, 0.25, 9.0, &[[478.0, 696.0, 2.0], [500.0, 698.0, 4.0]]),
    stroke(Part::LipLight, Kind::Light, 0.35, 3.4, &[[477.0, 643.0, 0.0], [488.0, 639.5, 0.7], [500.0, 642.5, 0.9]]),
    // Where they meet: all that lies between them, and the corners. They part at 458: a line that
    // went far past that would be drawn out over the cheeks as they open.
    stroke(Part::LipLine, Kind::Line, 2.0, 2.6, &[[447.0, 671.0, 0.4], [453.0, 672.0, 2.2], [460.0, 673.2, 6.2], [469.0, 674.0, 9.0], [484.0, 674.0, 10.3], [500.0, 674.5, 10.6]]),
    stroke(Part::LipLine, Kind::Shade, 0.7, 9.0, &[[448.0, 672.0, 1.0], [454.0, 673.0, 2.0]]),
    stroke(Part::LipLine, Kind::Lip, 0.35, 5.0, &[[456.0, 684.0, 1.0], [472.0, 689.0, 1.5], [500.0, 690.0, 1.5]]),
    // Under the lower lip.
    stroke(Part::LipShadow, Kind::Shade, 0.85, 14.0, &[[482.0, 713.0, 1.0], [491.0, 715.0, 4.0], [500.0, 716.0, 5.0]]),
    stroke(Part::LipShadow, Kind::Line, 0.35, 3.4, &[[468.0, 703.0, 0.0], [482.0, 708.0, 0.7], [500.0, 709.5, 1.0]]),
    stroke(Part::LipShadow, Kind::Light, 0.35, 16.0, &[[488.0, 744.0, 4.0], [500.0, 744.0, 6.0]]),
    // Warmth.
    stroke(Part::Rosy, Kind::Rosy, 0.55, 80.0, &[[330.0, 566.0, 14.0], [392.0, 566.0, 14.0]]),
    stroke(Part::Rosy, Kind::Rosy, 0.45, 24.0, &[[482.0, 582.0, 5.0], [500.0, 578.0, 10.0]]),
    stroke(Part::Rosy, Kind::Rosy, 0.35, 16.0, &[[398.0, 520.0, 2.0], [430.0, 518.0, 2.0]]),
    stroke(Part::Rosy, Kind::Rosy, 0.36, 30.0, &[[168.0, 474.0, 14.0], [162.0, 520.0, 14.0], [172.0, 575.0, 12.0]]),
    stroke(Part::Golden, Kind::Golden, 0.85, 100.0, &[[420.0, 400.0, 30.0], [500.0, 395.0, 40.0]]),
    stroke(Part::Golden, Kind::Golden, 0.85, 45.0, &[[470.0, 752.0, 12.0], [500.0, 755.0, 18.0]]),
    // Below the cheekbones, and round the side of the face.
    stroke(Part::CheekShade, Kind::Shade, 0.36, 100.0, &[[262.0, 470.0, 4.0], [262.0, 560.0, 8.0], [292.0, 640.0, 10.0], [350.0, 712.0, 6.0]]),
    stroke(Part::CheekShade, Kind::Light, 0.22, 34.0, &[[330.0, 536.0, 4.0], [385.0, 548.0, 8.0]]),
    // Under the eyes' outer corners the socket turns away.
    stroke(Part::Lids, Kind::Shade, 0.14, 24.0, &[[360.0, 466.0, 2.0], [352.0, 490.0, 4.0]]),
    stroke(Part::BrowShade, Kind::Shade, 0.2, 14.0, &[[482.0, 452.0, 1.0], [480.0, 474.0, 2.0]]),
    // Ink, thin at both ends of each line: the crease and the fold under the eye,
    stroke(Part::Lines, Kind::Ink, 0.95, 1.2, &[[371.0, 486.5, 0.0], [385.0, 480.5, 0.9], [401.0, 475.6, 1.5], [419.0, 474.4, 1.5], [433.0, 478.0, 0.8], [442.0, 487.0, 0.0]]),
    stroke(Part::Lines, Kind::Ink, 0.6, 1.2, &[[394.0, 518.0, 0.0], [404.0, 522.8, 0.5], [416.0, 524.0, 0.6], [429.0, 520.0, 0.0]]),
    // the nose's wing, and under it,
    stroke(Part::Lines, Kind::Ink, 0.95, 1.2, &[[471.0, 574.0, 0.0], [464.0, 579.5, 1.0], [460.3, 588.0, 1.6], [461.8, 595.0, 1.1], [465.5, 600.5, 0.0]]),
    stroke(Part::Lines, Kind::Ink, 0.95, 1.2, &[[472.0, 601.0, 0.0], [480.0, 598.5, 1.3], [488.0, 600.5, 0.0]]),
    // the corners of the mouth, where the lips meet and under the lower one,
    stroke(Part::Lines, Kind::Ink, 0.95, 1.2, &[[443.5, 668.6, 0.0], [449.0, 670.8, 1.4], [455.0, 672.3, 1.3], [466.0, 673.5, 0.0]]),
    stroke(Part::Lines, Kind::Ink, 0.8, 1.2, &[[468.0, 674.5, 0.0], [484.0, 674.5, 0.9], [500.0, 675.0, 1.3]]),
    stroke(Part::Lines, Kind::Ink, 0.75, 1.2, &[[481.0, 709.0, 0.0], [490.0, 711.0, 0.9], [500.0, 711.6, 1.2]]),
    // and the folds of the ear.
    stroke(Part::Lines, Kind::Ink, 0.9, 1.0, &[[155.5, 496.0, 0.0], [160.0, 488.5, 0.8], [167.5, 486.0, 1.1], [176.0, 491.5, 1.1], [183.5, 507.0, 0.8], [186.0, 524.0, 0.0]]),
    stroke(Part::Lines, Kind::Ink, 0.85, 1.0, &[[164.0, 503.0, 0.0], [160.5, 514.0, 0.8], [161.5, 526.0, 1.0], [167.0, 536.0, 0.7], [175.0, 540.5, 0.0]]),
];

/// What a mask has of an edge.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Edge {
    /// As it is.
    None,
    /// Only there as far as the painting is soft.
    Soft,
    /// A drawn shape, there as far as the painting is crisp; with a number, its edge is where it
    /// is that strong.
    Crisp(Option<f32>),
    /// Shade that draws in to an edge where it is this strong, as far as the painting is crisp.
    At(f32),
    /// The same, always.
    Always(f32),
    /// Comes once there is more than this of its part.
    From(f32),
}

/// How much of something lies on each texel of a piece of the picture.
struct Mask {
    part: Part,
    kind: Kind,
    edge: Edge,
    /// Its corner, and how many of the picture's texels each of its own is wide.
    at: [usize; 2],
    step: usize,
    size: [usize; 2],
    much: f32,
    px: Vec<u8>,
}

impl Mask {
    /// `of`: how much there is at a place on the picture, in its texels.
    fn new(part: Part, kind: Kind, [lo, hi]: [Vec2; 2], step: usize, width: usize, of: impl Fn(Vec2) -> f32 + Sync) -> Option<Mask> {
        let from = |v: f32| (v.max(0.0) as usize) / step;
        let at = [from(lo.x), from(lo.y)];
        let size = [(hi.x.ceil() as usize / step + 2).min(width / step).checked_sub(at[0])?, (hi.y.ceil() as usize / step + 2).min(N / step).checked_sub(at[1])?];
        if size[0] == 0 || size[1] == 0 {
            return None;
        }
        let mut all = vec![0f32; size[0] * size[1]];
        let run = size[1].div_ceil(8);
        std::thread::scope(|s| {
            for (p, out) in all.chunks_mut(run * size[0]).enumerate() {
                let of = &of;
                s.spawn(move || out.iter_mut().enumerate().for_each(|(i, o)| {
                    let q = Vec2::new((at[0] + i % size[0]) as f32 + 0.5, (at[1] + p * run + i / size[0]) as f32 + 0.5) * step as f32;
                    *o = of(q);
                }));
            }
        });
        let much = all.iter().copied().fold(0.0, f32::max);
        (much > 0.004).then(|| Mask { part, kind, edge: Edge::None, at: at.map(|v| v * step), step, size, much, px: all.iter().map(|v| (v / much * 255.0).round() as u8).collect() })
    }

    fn edged(self, edge: Edge) -> Mask {
        Mask { edge, ..self }
    }

    /// Add `k` of it to a row of the picture. `flat`: how deep the shapes with an edge are, which
    /// are one shape where they meet.
    fn row(&self, y: usize, k: f32, crisp: f32, on: &mut Row) {
        let (w, h) = (self.size[0], self.size[1]);
        // How much of it as it is, how much with an edge, and where that is.
        let (soft, hard, edge) = match self.edge {
            Edge::None => (k, 0.0, None),
            Edge::Soft => (k * (1.0 - crisp), 0.0, None),
            Edge::Crisp(at) => (0.0, k * crisp, at),
            Edge::At(t) => (k * (1.0 - crisp), k * crisp, Some(t)),
            Edge::Always(t) => (0.0, k, Some(t)),
            Edge::From(least) => (smooth(least, least + 0.12, k), 0.0, None),
        };
        if soft + hard <= 0.0 || y < self.at[1] || y >= self.at[1] + h * self.step {
            return;
        }
        let much = self.much / 255.0;
        let adds = self.kind.adds();
        // Patches a little softer, or a step would show where they cross to the coarser body.
        let band = if matches!(self.edge, Edge::Always(_)) { 14.0 } else { 5.0 };
        let mut put = |x: usize, v: f32| {
            if v <= 0.0 || x >= on.adds.len() {
                return;
            }
            if self.kind == Kind::Hatch {
                on.dark[x] = on.dark[x].max(v * much);
                return;
            }
            if self.kind == Kind::Ink {
                on.ink[x] = on.ink[x].max(v * much * soft);
                return;
            }
            let mut all = v * much * soft;
            if hard > 0.0 {
                let shape = hard * edge.map_or(v * much, |t| smooth(t * 255.0 - band, t * 255.0 + band, v) * FLAT * self.much);
                if matches!(self.edge, Edge::Always(_)) { all += shape } else { on.flat[x] = on.flat[x].max(shape) }
            }
            (0..3).for_each(|c| on.adds[x][c] += adds[c] * all);
        };
        if self.step == 1 {
            let row = (y - self.at[1]) * w;
            self.px[row..row + w].iter().enumerate().for_each(|(x, v)| put(self.at[0] + x, *v as f32));
            return;
        }
        let s = self.step as f32;
        let v = ((y - self.at[1]) as f32 + 0.5) / s - 0.5;
        let (j, fy) = (v.max(0.0) as usize, v.max(0.0).fract());
        let next = (j + 1).min(h - 1);
        let line: Vec<f32> = (0..w).map(|x| self.px[j * w + x] as f32 * (1.0 - fy) + self.px[next * w + x] as f32 * fy).collect();
        for x in 0..w * self.step {
            let u = ((x as f32 + 0.5) / s - 0.5).max(0.0);
            let i = u as usize;
            put(self.at[0] + x, line[i] * (1.0 - u.fract()) + line[(i + 1).min(w - 1)] * u.fract());
        }
    }
}

/// A row of the picture as it is painted: what is added to its colour, the shade that has edges,
/// and the ink.
struct Row {
    adds: Vec<[f32; 3]>,
    flat: Vec<f32>,
    ink: Vec<f32>,
    /// How deep the shade is that is hatched.
    dark: Vec<f32>,
}

/// Hatching: strokes side by side, one apart across `over`, that grow with the shade (0 to 1) and
/// break off here and there along `along`, which is about 1 for a stroke's length.
fn hatched(over: f32, along: f32, deep: f32) -> f32 {
    if deep <= 0.0 {
        return 0.0;
    }
    // Not quite straight.
    let over = over + 0.16 * (along * 2.3 + over * 0.31).sin();
    let n = over.floor() as i32 as u32;
    // Each stroke has its own ends, and some are lighter.
    let at = along * (0.8 + 0.5 * dice(n, 1)) + dice(n, 2);
    let own = dice(n, at.floor() as i32 as u32 ^ 77);
    let on = at - at.floor();
    let ends = smooth(0.0, 0.45, on) * smooth(1.0, 0.7, on);
    let wide = 0.36 * deep * ends * (0.55 + 0.6 * own);
    smooth(wide + 0.09, wide - 0.09, (over - over.floor() - 0.5).abs() * 2.0) * smooth(0.0, 0.14, wide) * (0.5 + 0.22 * own)
}

/// The same under the hair, on the head's half of the picture, whose texels are 0.16 mm.
fn hatched_by_hair(x: usize, y: usize, dark: f32) -> f32 {
    let p = Vec2::new(x as f32, y as f32);
    // Not in the ears.
    let ear = Vec2::new((0.5 - (p.x / N as f32 - 0.5).abs()) - 0.17, p.y / N as f32 - 0.515) / Vec2::new(0.036, 0.056);
    // Down the page to the left on both sides, as a right hand draws them.
    hatched(p.dot(Vec2::new(0.62, 0.785)) / 21.0, p.dot(Vec2::new(0.785, -0.62)) / 105.0, smooth(0.12, 0.6, dark) * smooth(0.9, 1.15, ear.length()))
}

/// And under the jaw and the cheekbone, by where it is on the body.
fn hatched_below(p: Vec3) -> f32 {
    let deep = smooth(0.35, 0.85, drawn_jaw(p)).max(0.55 * smooth(0.55, 1.0, under_cheek(p)));
    if deep <= 0.0 {
        return 0.0;
    }
    // Round the neck, up it, and in under the chin.
    let q = Vec2::new(p.x, p.z - 0.6);
    let round = q.x.atan2(q.y) * 0.55;
    hatched((p.y * 0.8 - q.length() * 0.5 + round * 0.55) / 0.042, (round * 0.83 - p.y * 0.4) / 0.2, deep)
}

/// How strong a shape with an edge is, against the deepest of the soft shade it is made of.
const FLAT: f32 = 0.72;

/// A line's places between the ones it is given by, smooth through them.
fn along(line: &[Vec3]) -> Vec<Vec3> {
    let mut out = vec![];
    for i in 0..line.len() - 1 {
        let at = |k: isize| line[(i as isize + k).clamp(0, line.len() as isize - 1) as usize];
        let (a, b, c, d) = (at(-1), at(0), at(1), at(2));
        const PARTS: usize = 6;
        out.extend((0..PARTS).map(|k| {
            let t = k as f32 / PARTS as f32;
            (b * 2.0 + (c - a) * t + (a * 2.0 - b * 5.0 + c * 4.0 - d) * t * t + (b * 3.0 - a - c * 3.0 + d) * t * t * t) * 0.5
        }));
    }
    out.push(*line.last().unwrap());
    out
}

/// How much of a stroke is at `p`: all of it on its line and out to its width, then less.
fn brushed(line: &[Vec3], soft: f32, p: Vec2) -> f32 {
    let mut far = f32::MAX;
    for w in line.windows(2) {
        let (a, b) = (w[0].truncate(), w[1].truncate());
        let t = ((p - a).dot(b - a) / (b - a).length_squared().max(1e-6)).clamp(0.0, 1.0);
        far = far.min(p.distance(a + (b - a) * t) - (w[0].z + (w[1].z - w[0].z) * t).max(0.0));
    }
    1.0 - smooth(0.0, 1.0, far / soft)
}

/// A line, how soft it is, and how strong.
type Drawn = (Vec<Vec3>, f32, f32);

/// The strokes of one part and kind on the head, on both sides, where they cross as one.
fn strokes(part: Part, kind: Kind, of: &[Drawn]) -> Vec<Mask> {
    // What light can't reach has an edge in a crisp painting: under the nose and the lower lip. The
    // cheek's shape is drawn as one with the jaw's ([`under_cheek`]); the rest stays soft.
    let shape = |s: &Drawn| kind == Kind::Shade && s.1 >= 6.0 && (part == Part::CheekShade || part == Part::LipShadow || part == Part::NoseShade && s.0[0].y > 600.0);
    let (broad, rest): (Vec<Drawn>, Vec<Drawn>) = of.iter().cloned().partition(shape);
    let mut out = vec![];
    if !broad.is_empty() {
        out.extend(lay_strokes(part, kind, &broad).into_iter().map(|m| m.edged(Edge::Soft)));
        if part != Part::CheekShade {
            // Where the soft one is half gone.
            let hard: Vec<Drawn> = broad.iter().map(|(line, soft, much)| (line.iter().map(|p| Vec3::new(p.x, p.y, p.z + soft * 0.4)).collect(), 1.4, much * FLAT)).collect();
            out.extend(lay_strokes(part, kind, &hard).into_iter().map(|m| m.edged(Edge::Crisp(None))));
        }
    }
    if !rest.is_empty() {
        out.extend(lay_strokes(part, kind, &rest));
    }
    out
}

fn lay_strokes(part: Part, kind: Kind, of: &[Drawn]) -> Vec<Mask> {
    let k = N as f32 / 1000.0;
    let all: Vec<_> = of.iter().map(|(line, soft, much)| (along(&line.iter().map(|p| *p * k).collect::<Vec<_>>()), soft * k, *much)).collect();
    let (mut lo, mut hi) = (Vec2::MAX, Vec2::MIN);
    let mut soft = f32::MAX;
    for (line, s, _) in &all {
        soft = soft.min(*s);
        line.iter().for_each(|p| (lo, hi) = (lo.min(p.truncate() - p.z - s), hi.max(p.truncate() + p.z + s)));
    }
    let step = if soft > 24.0 { 4 } else { 1 };
    let mid = N as f32 / 2.0;
    let wide = [Vec2::new(lo.x, lo.y), Vec2::new(N as f32 - lo.x, hi.y)];
    let value = |p: Vec2| {
        let left = if step > 1 { left_at(p) } else { 1.0 };
        let p = Vec2::new(mid - (p.x - mid).abs(), p.y);
        all.iter().map(|(line, soft, much)| (brushed(line, *soft, p) * much).powi(3)).sum::<f32>().cbrt() * left
    };
    // Two pieces when the sides are far apart.
    if hi.x < mid - 40.0 {
        let sides = [[lo, hi], [Vec2::new(N as f32 - hi.x, lo.y), Vec2::new(N as f32 - lo.x, hi.y)]];
        return sides.into_iter().filter_map(|b| Mask::new(part, kind, b, step, N, value)).collect();
    }
    Mask::new(part, kind, wide, step, N, value).into_iter().collect()
}

/// Everything that is the same on every head.
/// Make ready what is painted on every skin.
pub(crate) fn warm() {
    std::thread::scope(|s| {
        s.spawn(broad);
        s.spawn(face);
        s.spawn(places);
    });
}

fn face() -> &'static [Mask] {
    static FACE: OnceLock<Vec<Mask>> = OnceLock::new();
    FACE.get_or_init(|| {
        let mut groups: Vec<(Part, Kind, Vec<Drawn>)> = vec![];
        for s in STROKES {
            let one = (s.line.iter().map(|p| Vec3::from(*p)).collect::<Vec<_>>(), s.soft, s.much);
            // Fine ones and broad ones apart: broad ones take less room.
            let like = |g: &&mut (Part, Kind, Vec<Drawn>)| g.0 == s.part && g.1 == s.kind && (g.2[0].1 > 11.8) == (s.soft > 11.8);
            match groups.iter_mut().find(like) {
                Some(g) => g.2.push(one),
                None => groups.push((s.part, s.kind, vec![one])),
            }
        }
        groups.iter().flat_map(|(p, k, of)| strokes(*p, *k, of)).collect()
    })
}

/// How wide the broad masks' texels are.
const BROAD: usize = 4;
const M: usize = N / BROAD;

/// The body as people have it, near where the packed one is at the neck. The packed one's neck
/// has other proportions, so what is even on it is jagged on anyone.
pub fn stood() -> &'static [Vec3] {
    static AT: OnceLock<Vec<Vec3>> = OnceLock::new();
    AT.get_or_init(|| crate::body::usual().iter().map(|p| *p + Vec3::new(0.0, 0.14, 0.63)).collect())
}

/// Where on the packed body each broad texel is: the body's half, then the head's.
fn places() -> &'static [Vec<Vec3>; 2] {
    static AT: OnceLock<[Vec<Vec3>; 2]> = OnceLock::new();
    AT.get_or_init(|| places_on(&Body::get().base))
}

fn places_on(at: &[Vec3]) -> [Vec<Vec3>; 2] {
        let body = Body::get();
        let skin = &body.parts[0];
        let run = body.indices[skin.start..skin.start + skin.len].as_chunks::<3>().0;
        [false, true].map(|head| {
            let tris: Vec<u32> = run.iter().filter(|t| sheet::on_head(t[0] as usize) == head).flatten().copied().collect();
            let uv = if head { sheet::head() } else { &body.uv };
            let of = |k: usize| paint::spread(uv, &tris, &body.verts.iter().map(|v| at[*v as usize][k]).collect::<Vec<_>>(), M);
            let (x, y, z) = (of(0), of(1), of(2));
            (0..M * M).map(|i| Vec3::new(x[i], y[i], z[i])).collect()
        })
}

/// How much of what is painted on the head alone there is at each of its broad texels: none where
/// the head's half ends and the body's goes on, so no edge shows there.
fn apart() -> &'static [f32] {
    static AT: OnceLock<Vec<f32>> = OnceLock::new();
    AT.get_or_init(|| {
        let body = Body::get();
        let skin = &body.parts[0];
        let run = &body.indices[skin.start..skin.start + skin.len];
        let mut on = vec![[false; 2]; body.base.len()];
        run.iter().for_each(|i| on[body.verts[*i as usize] as usize][sheet::on_head(*i as usize) as usize] = true);
        // Only the neck: the mouth and the eyes' sockets are the head's too.
        let ends: Vec<Vec3> = on.iter().zip(&body.base).filter(|(on, _)| **on == [true; 2]).map(|(_, p)| *p).collect();
        places()[1].iter().map(|p| smooth(0.05, 0.6, ends.iter().map(|e| e.distance_squared(*p)).fold(f32::MAX, f32::min).sqrt())).collect()
    })
}

/// [`apart`] at a place on the head's half.
fn left_at(p: Vec2) -> f32 {
    let at = |v: f32| (v.max(0.0) as usize / BROAD).min(M - 1);
    apart()[at(p.y) * M + at(p.x)]
}

/// Broad, smooth noise: from -1 to 1, about as wide as one is.
pub(crate) fn drift(p: Vec3, seed: u32) -> f32 {
    let (c, f) = (p.floor(), p.fract_gl());
    let f = f * f * (3.0 - 2.0 * f);
    let at = |x: i32, y: i32, z: i32| {
        let q = c.as_ivec3() + wundur_render::glam::IVec3::new(x, y, z);
        let mut h = (q.x as u32).wrapping_mul(0x8da6_b343) ^ (q.y as u32).wrapping_mul(0xd816_3841) ^ (q.z as u32).wrapping_mul(0xcb1a_b31f) ^ seed.wrapping_mul(0x9e37_79b1);
        h = (h ^ (h >> 13)).wrapping_mul(0x85eb_ca6b);
        (h ^ (h >> 16)) as f32 / u32::MAX as f32 * 2.0 - 1.0
    };
    let mix = |a: f32, b: f32, k: f32| a + (b - a) * k;
    let row = |y, z| mix(at(0, y, z), at(1, y, z), f.x);
    mix(mix(row(0, 0), row(1, 0), f.y), mix(row(0, 1), row(1, 1), f.y), f.z)
}

/// The brush's changes: how much lighter, and how much warmer.
fn varied(p: Vec3) -> [f32; 2] {
    // The two sides aren't alike, and strokes lie a little aslant.
    let q = Vec3::new(p.x + p.y * 0.35, p.y - p.x * 0.35, p.z);
    // Broader down the body, whose parts are larger than a face's.
    let face = smooth(4.4, 5.6, p.y);
    let at = |k: f32, seed: u32| drift(q * 1.5 * k, seed) * 0.62 + drift(q * 3.4 * k + 7.3, seed + 1) * 0.38 * k;
    let of = |seed: u32| at(1.0, seed) * face + at(0.42, seed + 40) * (1.0 - face);
    [of(11), of(23)].map(|v| (v * 1.7).clamp(-1.0, 1.0))
}

/// How far under the jaw a place is: none on the face, all of it under the chin, and out in a
/// point down the neck.
pub fn under_jaw(p: Vec3) -> f32 {
    let line = 6.2 + (1.4 - p.z) * 0.9;
    let under = smooth(0.0, 0.3, line - p.y);
    let end = 5.98 + 0.6 * p.x.abs();
    under * smooth(end - 0.22, end + 0.22, p.y) * smooth(-0.35, 0.35, p.z)
}

/// The same as a shape to draw: its lower edge runs up behind the ear, not round the neck.
fn drawn_jaw(p: Vec3) -> f32 {
    let line = 6.2 + (1.4 - p.z) * 0.9;
    let end = 5.98 + 0.6 * p.x.abs() + 0.95 * smooth(0.82, 0.4, p.z);
    smooth(0.0, 0.3, line - p.y) * smooth(end - 0.22, end + 0.22, p.y) * smooth(0.3, 0.45, p.z)
}

/// The side of the face below the cheekbone, from under the ear down to the jaw: half where
/// its edge is.
fn under_cheek(p: Vec3) -> f32 {
    let on = (p.z - 0.88).max(0.0);
    let line = 6.76 - 0.7 * on - 1.35 * on * on;
    let jaw = 6.2 + (1.4 - p.z) * 0.9;
    smooth(-0.12, 0.12, line - p.y) * smooth(jaw - 0.3, jaw - 0.15, p.y) * smooth(0.45, 0.65, p.z)
}

/// The front of the neck, down to the collarbones: 0 to 1.
pub fn neck(p: Vec3) -> f32 {
    smooth(0.0, 0.25, 6.2 + (1.4 - p.z) * 0.9 - p.y) * smooth(4.75, 5.1, p.y) * smooth(1.3, 0.95, p.x.abs())
}

/// How abs stand out at a place of [`stood`]: the two columns down the front in blocks, three
/// pairs above the navel and a longer, softer one below it, and the lines from the hips toward
/// the groin. From about -0.6 in a groove to 1 on a block; none off the front of the belly.
pub fn abs(p: Vec3) -> f32 {
    const NAVEL: f32 = 2.1;
    const RIBS: f32 = 3.45;
    const LOW: f32 = 0.75;
    let front = smooth(1.3, 1.75, p.z);
    if front <= 0.0 || p.y < LOW - 0.4 || p.y > RIBS + 0.5 {
        return 0.0;
    }
    // Each column wider up by the ribs.
    let wide = 0.5 + 0.18 * smooth(LOW, RIBS, p.y);
    let u = p.x.abs() / wide;
    // The lines between them rise to the sides, and the two sides don't quite meet level.
    let y = p.y - 0.12 * u.min(1.2) * u.min(1.2) - if p.x > 0.0 { 0.04 } else { 0.0 };
    // Rows over the navel, shorter going up; one long and softer under it.
    const ROWS: [f32; 4] = [0.0, 0.37, 0.71, 1.0];
    let (from, to, much) = if y < NAVEL {
        (LOW, NAVEL, 0.6)
    } else {
        let t = ((y - NAVEL) / (RIBS - NAVEL)).min(0.999);
        let k = ROWS.windows(2).position(|r| t < r[1]).unwrap_or(2);
        (NAVEL + ROWS[k] * (RIBS - NAVEL), NAVEL + ROWS[k + 1] * (RIBS - NAVEL), 1.0)
    };
    // Each a rounded dome, highest in its middle.
    let (cu, cv) = (u * 2.0 - 1.0, ((y - from) / (to - from)) * 2.0 - 1.0);
    let round = (cu.abs().powf(2.6) + cv.abs().powf(2.6)).powf(1.0 / 2.6);
    let block = if u < 1.0 { smooth(1.05, 0.15, round) * much } else { 0.0 };
    // Fading out past the ends, and into the sides.
    let ends = smooth(LOW - 0.35, LOW + 0.1, p.y) * smooth(RIBS + 0.45, RIBS - 0.05, p.y);
    let side = 1.0 - smooth(1.0, 1.4, u);
    // The lines from the front of the hips down toward the middle.
    let (a, b) = (Vec2::new(1.2, 1.45), Vec2::new(0.45, 0.35));
    let q = Vec2::new(p.x.abs(), p.y);
    let t = ((q - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
    let line = (-(q.distance(a.lerp(b, t)) / 0.09).powi(2)).exp() * smooth(0.0, 0.2, t) * smooth(1.0, 0.75, t);
    front * (ends * (block - 0.2 * side * (1.0 - block)) - 0.4 * line)
}

/// The ink on the neck, by where it is on the body: along the cords from the collarbones up, and
/// along the collarbones.
fn neck_lines(p: Vec3) -> f32 {
    let q = Vec2::new(p.x.abs(), p.y);
    if p.z < 0.2 || q.x > 1.7 || p.y < 4.6 || p.y > 6.2 {
        return 0.0;
    }
    // Wide in the middle and nothing at the ends.
    let line = |a: Vec2, b: Vec2, wide: f32, bend: f32| {
        let t = ((q - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
        let wide = wide * (4.0 * t * (1.0 - t)).sqrt();
        smooth(wide + 0.012, wide - 0.012, q.distance(a.lerp(b, t) + (b - a).perp() * bend * t * (1.0 - t))) * smooth(0.0, 0.012, wide)
    };
    0.75 * line(Vec2::new(0.1, 5.42), Vec2::new(0.27, 5.8), 0.012, -0.5).max(line(Vec2::new(0.2, 5.33), Vec2::new(1.15, 5.5), 0.015, 0.4))
}

/// Where on the head's half or the body's something is that is by its place on a body as people
/// have it ([`stood`]): whether it is the head's, from which texel to which, millimetres from one
/// to the next, and the place of a point there (texels).
type ByPlace = (bool, [usize; 2], [usize; 2], f32, Box<dyn Fn(Vec2) -> Option<Vec3> + Sync>);

pub(crate) fn laid_by_place(f: &dyn Fn(Vec3) -> bool) -> Vec<ByPlace> {
    static AT: OnceLock<[Vec<Vec3>; 2]> = OnceLock::new();
    let halves = AT.get_or_init(|| places_on(stood()));
    halves.iter().enumerate().filter_map(|(head, at)| {
        let (mut lo, mut hi, mut far, mut n) = ([usize::MAX; 2], [0; 2], 0.0, 0.0f32);
        for i in (0..M * M).filter(|i| at[*i] != Vec3::ZERO && f(at[*i])) {
            let p = [i % M, i / M];
            (lo, hi) = (std::array::from_fn(|k| lo[k].min(p[k])), std::array::from_fn(|k| hi[k].max(p[k])));
            if p[0] + 1 < M && at[i + 1] != Vec3::ZERO && at[i + 1].distance(at[i]) < 0.3 {
                (far, n) = (far + at[i + 1].distance(at[i]), n + 1.0);
            }
        }
        (n > 0.0).then(|| {
            let place = move |p: Vec2| {
                let q = p / BROAD as f32 - 0.5;
                let (x, y) = (q.x.max(0.0) as usize, q.y.max(0.0) as usize);
                let get = |x: usize, y: usize| at[y.min(M - 1) * M + x.min(M - 1)];
                let four = [get(x, y), get(x + 1, y), get(x, y + 1), get(x + 1, y + 1)];
                if four.contains(&Vec3::ZERO) || four[1..].iter().any(|v| v.distance(four[0]) > 0.5) {
                    return None;
                }
                let (u, v) = (q.x - q.x.floor(), q.y - q.y.floor());
                Some(four[0].lerp(four[1], u).lerp(four[2].lerp(four[3], u), v))
            };
            (head == 1, lo.map(|v| v.saturating_sub(2) * BROAD), hi.map(|v| ((v + 3) * BROAD).min(N)), far / n / BROAD as f32 * 100.0, Box::new(place) as _)
        })
    }).collect()
}

/// Something laid by where it is on the body, too fine for the broad masks: `f` at a place.
fn fine(at: &[Vec3], part: Part, kind: Kind, f: &(dyn Fn(Vec3) -> f32 + Sync)) -> Option<Mask> {
    // Where it may be: around the broad texels that have some near them.
    let near = |i: usize| at[i] != Vec3::ZERO && [Vec3::ZERO, Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y].iter().any(|d| [0.01, 0.03].iter().any(|k| f(at[i] + *d * *k) > 0.0));
    let (mut lo, mut hi) = (Vec2::MAX, Vec2::MIN);
    for i in (0..M * M).filter(|i| near(*i)) {
        let p = Vec2::new((i % M) as f32, (i / M) as f32) * BROAD as f32;
        (lo, hi) = (lo.min(p - 4.0), hi.max(p + 8.0));
    }
    if lo.x > hi.x {
        return None;
    }
    Mask::new(part, kind, [lo, hi], 1, N, |p| {
        let q = p / BROAD as f32 - 0.5;
        let (x, y) = (q.x.max(0.0) as usize, q.y.max(0.0) as usize);
        let get = |x: usize, y: usize| at[y.min(M - 1) * M + x.min(M - 1)];
        let four = [get(x, y), get(x + 1, y), get(x, y + 1), get(x + 1, y + 1)];
        // Off the skin's pieces there is no place.
        if four.contains(&Vec3::ZERO) || four[1..].iter().any(|v| v.distance(four[0]) > 0.5) {
            return 0.0;
        }
        let (u, v) = (q.x - q.x.floor(), q.y - q.y.floor());
        f(four[0].lerp(four[1], u).lerp(four[2].lerp(four[3], u), v))
    })
}

/// Those laid by where they are on the body, on either half.
fn broad() -> &'static [Vec<Mask>; 2] {
    static BROAD_ONES: OnceLock<[Vec<Mask>; 2]> = OnceLock::new();
    BROAD_ONES.get_or_init(|| {
        let body = Body::get();
        let middle = |of: &[usize]| of.iter().map(|&i| body.base[i]).sum::<Vec3>() / of.len().max(1) as f32;
        // Where blood shows on a hand: the knuckles and the tips.
        let mut red: Vec<(Vec3, f32, f32)> = vec![];
        for j in body.joints.iter().filter(|j| j.name.contains("Hand") && j.name.ends_with(['1', '2', '3'])) {
            let first = j.name.ends_with('1');
            red.push((middle(&j.head), if first { 0.2 } else { 0.13 }, if first { 0.75 } else { 0.85 }));
            if j.name.ends_with('3') {
                red.push((middle(&j.tail), 0.2, 1.0));
            }
        }
        let (packed, stood) = (places(), places_on(stood()));
        [false, true].map(|head| {
            let all = [Vec2::ZERO, Vec2::splat(N as f32 - 1.0)];
            let of = |part: Part, kind: Kind, f: &(dyn Fn(Vec3) -> f32 + Sync)| {
                // The hands' places are the packed body's joints.
                let at = if part == Part::Body && kind == Kind::Rosy { &packed[head as usize] } else { &stood[head as usize] };
                Mask::new(part, kind, all, BROAD, N, |p| {
                    let q = at[(p.y as usize / BROAD) * M + p.x as usize / BROAD];
                    if q == Vec3::ZERO { 0.0 } else { f(q).max(0.0) }
                })
            };
            let hands = |p: Vec3| {
                if p.x.abs() < 3.2 { return 0.0 }
                red.iter().map(|(c, r, k)| k * (1.0 - smooth(0.0, 1.0, c.distance(p) / (r * 2.0)))).fold(0.0, f32::max)
            };
            // Under the collarbones, and beside the neck's cords.
            let chest = |p: Vec3| 0.3 * smooth(0.0, 0.7, p.z) * smooth(2.1, 1.2, p.x.abs()) * smooth(0.45, 0.0, (p.y - 4.75 - 0.1 * p.x.abs()).abs());
            let collar = |p: Vec3| 0.42 * smooth(0.1, 0.7, p.z) * smooth(0.12, 0.45, p.x.abs()) * smooth(1.7, 0.9, p.x.abs()) * smooth(0.22, 0.0, (p.y - 4.9 - 0.16 * p.x.abs()).abs());
            [
                of(Part::JawShade, Kind::Shade, &|p| 0.8 * under_jaw(p)).map(|m| m.edged(Edge::Soft)),
                of(Part::JawShade, Kind::Shade, &|p| 0.8 * drawn_jaw(p)).map(|m| m.edged(Edge::Crisp(Some(0.5)))),
                of(Part::CheekShade, Kind::Shade, &|p| 0.42 * under_cheek(p)).map(|m| m.edged(Edge::Crisp(Some(0.5)))),
                fine(&stood[head as usize], Part::Hatch, Kind::Ink, &hatched_below),
                fine(&stood[head as usize], Part::Lines, Kind::Ink, &neck_lines),
                of(Part::Brush, Kind::Shade, &|p| 0.17 * -varied(p)[0]),
                of(Part::Brush, Kind::Light, &|p| 0.36 * varied(p)[0]),
                of(Part::Brush, Kind::Rosy, &|p| 0.4 * varied(p)[1]),
                of(Part::Brush, Kind::Golden, &|p| 0.45 * -varied(p)[1]),
                of(Part::Body, Kind::Rosy, &|p| if head { 0.0 } else { hands(p) }),
                of(Part::Body, Kind::Golden, &|p| if head { 0.0 } else { 2.0 * chest(p) }),
                of(Part::Body, Kind::Shade, &|p| if head { 0.0 } else { collar(p) }),
                of(Part::Abs, Kind::Shade, &|p| if head { 0.0 } else { 0.5 * -abs(p) }),
                of(Part::Abs, Kind::Light, &|p| if head { 0.0 } else { 0.16 * abs(p) }),
            ]
            .into_iter()
            .flatten()
            .collect()
        })
    })
}

/// Patches of skin a little redder, more golden, darker and lighter than the rest, as an artist
/// lays flat colours beside each other. They lie by where they are on the body, so they run over
/// the join at the neck; each pattern has others.
fn patches(pattern: u32) -> [Vec<Mask>; 2] {
    static AT: OnceLock<[Vec<Vec3>; 2]> = OnceLock::new();
    let at = AT.get_or_init(|| places_on(stood()));
    [0, 1].map(|half| {
        let all = [Vec2::ZERO, Vec2::splat(N as f32 - 1.0)];
        [(Kind::Rosy, 0.6, 1), (Kind::Golden, 0.45, 2), (Kind::Shade, 0.19, 3), (Kind::Light, 0.4, 4)]
            .into_iter()
            .filter_map(|(kind, much, seed)| {
                let seed = seed * 101 + pattern * 1009;
                Mask::new(Part::Patches, kind, all, BROAD, N, |p| {
                    let p = at[half][(p.y as usize / BROAD) * M + p.x as usize / BROAD];
                    if p == Vec3::ZERO { return 0.0 }
                    // Larger down the body, whose parts are larger than a face's.
                    let k = 1.0 + 1.1 * smooth(4.4, 5.6, p.y);
                    // Bent, or they would be round.
                    let bent = p * k + Vec3::new(drift(p * k * 2.1, seed + 11), drift(p * k * 2.1, seed + 12), 0.0) * 0.45;
                    // Taller than wide or the other way about: strokes lie aslant.
                    let q = Vec3::new(bent.x + bent.y * 0.5, (bent.y - bent.x * 0.5) * 0.8, bent.z);
                    // Not on the chest: its shape is soft shade, which patches would cover.
                    let chest = smooth(0.2, 0.6, p.z) * smooth(2.6, 3.0, p.y) * smooth(5.25, 4.95, p.y) * smooth(2.0, 1.6, p.x.abs());
                    (1.0 - chest) * much * (0.5 + 0.5 * (drift(q, seed) * 0.8 + drift(q * 2.6, seed + 5) * 0.2)).clamp(0.0, 1.0)
                })
                .map(|m| m.edged(Edge::Always(0.63)))
            })
            .collect()
    })
}

/// A number from 0 to 1, the same for the same two.
fn dice(a: u32, b: u32) -> f32 {
    let mut h = a.wrapping_mul(0x9e37_79b1) ^ b.wrapping_mul(0x85eb_ca77);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    (h ^ (h >> 15)) as f32 / u32::MAX as f32
}

/// Where the small marks go on the head's picture, in its thousandths: a middle, how far from it,
/// and how the lines there lie, in degrees. Off the eyes, the nostrils and the mouth.
const SPOTS: [([f32; 2], [f32; 2], f32); 9] = [
    ([345.0, 575.0], [45.0, 32.0], 25.0),
    ([655.0, 575.0], [45.0, 32.0], -25.0),
    ([345.0, 575.0], [45.0, 32.0], 25.0),
    ([655.0, 575.0], [45.0, 32.0], -25.0),
    ([500.0, 392.0], [105.0, 24.0], 0.0),
    ([500.0, 530.0], [14.0, 14.0], 0.0),
    ([370.0, 680.0], [26.0, 32.0], 60.0),
    ([630.0, 680.0], [26.0, 32.0], -60.0),
    ([500.0, 752.0], [38.0, 12.0], 0.0),
];
/// How many there are at most.
const MARKS: u32 = 27;

/// Small marks drawn on the face, as an artist leaves them: a short stroke or two, a nick of light,
/// a few dots. Pale and few enough not to look like scratches. Each comes at its own place on the slider.
fn marks(pattern: u32) -> Vec<Mask> {
    let k = N as f32 / 1000.0;
    (0..MARKS)
        .filter_map(|i| {
            let seed = pattern * 7919 + i;
            let d = |n: u32| dice(seed, n);
            let (at, far, lean) = SPOTS[i as usize % SPOTS.len()];
            let at = Vec2::new(at[0] + (d(1) * 2.0 - 1.0) * far[0], at[1] + (d(2) * 2.0 - 1.0) * far[1]);
            let along = Vec2::from_angle((lean + (d(3) - 0.5) * 50.0).to_radians());
            let side = along.perp();
            // A line through the middle, a little bent, thin at its ends.
            let line = |mid: Vec2, long: f32, wide: f32, bend: f32| -> Vec<Vec3> {
                [(-1.0, 0.0), (-0.3, 1.0), (0.4, 0.8), (1.0, 0.0)].iter().map(|(t, w): &(f32, f32)| (mid + along * long * *t + side * bend * (1.0 - t * t)).extend(wide * w) * k).collect()
            };
            let long = 3.5 + 3.5 * d(4);
            let bend = (d(5) - 0.5) * 3.0;
            let (kind, much, lines): (Kind, f32, Vec<Vec<Vec3>>) = match (d(6) * 10.0) as u32 {
                0..=1 => (Kind::Shade, 0.5, (0..1 + (d(7) * 2.0) as u32).map(|j| line(at + side * 4.0 * j as f32 + along * 3.0 * (dice(seed, 20 + j) - 0.5), long * (1.0 - 0.25 * j as f32), 0.4, bend)).collect()),
                2..=5 => (Kind::Light, 0.75, vec![line(at, long * 0.8, 0.5, bend)]),
                _ => (Kind::Shade, 0.45, (0..2 + (d(7) * 3.0) as u32).map(|j| {
                    let c = at + Vec2::new(dice(seed, 30 + j) - 0.5, dice(seed, 40 + j) - 0.5) * 17.0;
                    let r = 0.4 + 0.7 * dice(seed, 50 + j);
                    vec![c.extend(r) * k, (c + Vec2::new(0.4, 0.2)).extend(r) * k]
                }).collect()),
            };
            let soft = 1.1 * k;
            let (lo, hi) = lines.iter().flatten().fold((Vec2::MAX, Vec2::MIN), |(lo, hi), p| (lo.min(p.truncate() - p.z - soft), hi.max(p.truncate() + p.z + soft)));
            let drawn: Vec<Vec<Vec3>> = lines.iter().map(|l| crate::painting::along(l)).collect();
            let mask = Mask::new(Part::Marks, kind, [lo, hi], 1, N, |p| much * drawn.iter().map(|l| brushed(l, soft, p)).fold(0.0, f32::max))?;
            // The first are there from the start.
            let order = (i * 11 % MARKS) as f32 / MARKS as f32;
            Some(mask.edged(Edge::From(order * 0.88)))
        })
        .collect()
}

/// What one pattern has: its patches on the body's half and the head's, and its marks.
type Own = ([Vec<Mask>; 2], Vec<Mask>);

/// The pattern drawn last is kept, as the other sliders are moved more often than that one.
fn own(pattern: u32) -> Arc<Own> {
    static LAST: Mutex<Option<(u32, Arc<Own>)>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    match &*last {
        Some((p, own)) if *p == pattern => own.clone(),
        _ => {
            let made = Arc::new((patches(pattern), marks(pattern)));
            *last = Some((pattern, made.clone()));
            made
        }
    }
}

/// What the painting depends on beside its sliders: where the brows and the hair are.
pub struct Cast(Vec<Mask>);

/// Whether any of that is painted.
pub fn casts(much: &Amounts) -> bool {
    [Part::BrowShade, Part::HairShade, Part::Hatch].iter().any(|p| much[*p as usize] > 0.0)
}

/// The settings that say where those are.
pub fn cast_by(s: &Settings) -> Vec<f32> {
    crate::SLIDERS.iter().filter(|x| matches!(x.group, "Brows" | "Hair position" | "Undercut" | "Hair shape") || matches!(x.id, "toon_brows" | "toon_hair" | "hair_mirror" | "hair_length" | "hair_front")).map(|x| s.of(x.id)).collect()
}

impl Cast {
    /// `brows`: what is worn as them. `hair`: its surface as it lies on the packed head, its
    /// triangles in metres.
    pub fn new(s: &Settings, brows: Option<&str>, hair: Option<&[[Vec3; 3]]>) -> Cast {
        let mut out = vec![];
        if let Some(id) = brows {
            // Under the brow, deepest toward the nose.
            let line: Vec<Vec3> = brows::Worn::new(id).on_face(s).into_iter().map(|(p, t)| Vec3::new((1.0 - p.x) * 1000.0, p.y * 1000.0 + 9.0, 5.0 - 3.0 * t)).collect();
            if line.len() > 1 {
                let half = line.len() / 2;
                out.extend(strokes(Part::BrowShade, Kind::Shade, &[(line.clone(), 13.0, 0.2), (line[..=half].to_vec(), 15.0, 0.34)]));
            }
        }
        if let Some(hair) = hair {
            let mut near = Under::default();
            near.add(hair.iter().map(|t| (*t, [Vec3::Y; 3])));
            let at = &places()[1];
            // Below the hair more than beside it.
            const FAR: f32 = 0.02;
            let shade = |p: Vec2| {
                let q = at[(p.y as usize / BROAD) * M + p.x as usize / BROAD] * 0.1;
                // Not down the neck, nor behind the ears.
                let on = left_at(p) * smooth(0.0, 0.05, q.z);
                if on <= 0.0 {
                    return 0.0;
                }
                let of = |up: f32| near.nearest(q + Vec3::new(0.0, up, up * 0.4)).map_or(0.0, |n| 1.0 - smooth(0.002, FAR, n.0));
                0.68 * on * (of(0.0) * 0.45 + of(0.008) * 0.55)
            };
            if let Some(m) = Mask::new(Part::HairShade, Kind::Shade, [Vec2::ZERO, Vec2::new(N as f32 - 1.0, N as f32 * 0.88)], BROAD, N, shade) {
                out.push(Mask { part: Part::Hatch, kind: Kind::Hatch, px: m.px.clone(), ..m });
                out.push(m.edged(Edge::At(0.4)));
            }
        }
        Cast(out)
    }
}

/// Lay the painting on the skin's picture (laid out as [`sheet`] says). `cloth`: how much of
/// what is drawn on the body's half isn't skin.
pub fn lay(px: &mut [u8], much: &Amounts, hand: Hand, cast: &Cast, cloth: impl Fn(usize) -> f32 + Sync) {
    if much.iter().all(|k| *k <= 0.0) {
        return;
    }
    let [body, head] = broad();
    let own = [Part::Patches, Part::Marks].iter().any(|p| much[*p as usize] > 0.0).then(|| own(hand.pattern));
    let (patches, marks): ([&[Mask]; 2], &[Mask]) = own.as_deref().map_or(([&[], &[]], &[]), |o| ([&o.0[0], &o.0[1]], &o.1));
    let on = |m: &&Mask| much[m.part as usize] > 0.0;
    let left: Vec<&Mask> = body.iter().chain(patches[0]).filter(on).collect();
    let right: Vec<&Mask> = head.iter().chain(patches[1]).chain(face()).chain(&cast.0).chain(marks).filter(on).collect();
    let run = N.div_ceil(12);
    std::thread::scope(|s| {
        for (part, px) in px.chunks_mut(run * N * 8).enumerate() {
            let (left, right, cloth) = (&left, &right, &cloth);
            s.spawn(move || {
                let mut on = Row { adds: vec![[0.0; 3]; N], flat: vec![0.0; N], ink: vec![0.0; N], dark: vec![0.0; N] };
                for (y, row) in px.chunks_mut(N * 8).enumerate() {
                    let y = part * run + y;
                    let (a, b) = row.split_at_mut(N * 4);
                    for (row, masks, body) in [(a, left, true), (b, right, false)] {
                        on.adds.fill([0.0; 3]);
                        on.flat.fill(0.0);
                        on.ink.fill(0.0);
                        on.dark.fill(0.0);
                        masks.iter().for_each(|m| m.row(y, much[m.part as usize], hand.crisp, &mut on));
                        let hatch = much[Part::Hatch as usize];
                        if hatch > 0.0 && !body {
                            (0..N).filter(|x| on.dark[*x] > 0.0).collect::<Vec<_>>().into_iter().for_each(|x| on.ink[x] = on.ink[x].max(hatched_by_hair(x, y, on.dark[x]) * hatch.min(1.0)));
                        }
                        for (x, p) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                            let shade = Kind::Shade.adds();
                            let mut a: [f32; 3] = std::array::from_fn(|c| on.adds[x][c] + shade[c] * on.flat[x]);
                            if a == [0.0; 3] && on.ink[x] == 0.0 {
                                continue;
                            }
                            if body {
                                let k = 1.0 - cloth(y * N + x);
                                a = a.map(|v| v * k);
                            }
                            // Pale skin's shade is rosier: as deep a yellow would look sickly.
                            let pale = pale(p[2]);
                            for (c, k) in [(0, 0.25), (2, 0.45)] {
                                if a[c] < 0.0 { a[c] *= 1.0 - k * pale }
                            }
                            let k = on.ink[x].min(1.0) * 0.96 * if body { 1.0 - cloth(y * N + x) } else { 1.0 };
                            for c in 0..3 {
                                let was = p[c] as f32;
                                let v = was * a[c].exp();
                                // Light runs out toward white instead of stopping at it.
                                let v = if v > was { was + (v - was) * ((255.0 - was) / 70.0).min(1.0) } else { v }.min(255.0);
                                p[c] = (v + (paint::INK[c] * 0.6 - v) * k + 0.5) as u8;
                            }
                        }
                    }
                }
            });
        }
    });
}

/// How pale skin is, by its blue: none of it up to a light brown.
pub fn pale(blue: u8) -> f32 {
    1.0 - ((255.0 - blue as f32) / 150.0).min(1.0)
}

/// Skin pinker (below zero) or more golden: what is left of red, green and blue.
pub fn warmed(k: f32) -> [f32; 3] {
    if k < 0.0 { [1.0 - 0.02 * k, 1.0 + 0.07 * k, 1.0 - 0.1 * k] } else { [1.0 + 0.07 * k, 1.0 + 0.02 * k, 1.0 - 0.27 * k] }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Human;

    fn picture(h: &mut Human) -> Vec<u8> {
        h.paint();
        h.model.images[0].as_ref().unwrap().levels[0].2.clone()
    }

    /// How much brighter one side of each seam of the skin is than the other, the worst first.
    fn steps(px: &[u8]) -> Vec<f32> {
        let body = Body::get();
        let skin = &body.parts[0];
        let mut sides: std::collections::HashMap<u16, Vec<usize>> = Default::default();
        for i in &body.indices[skin.start..skin.start + skin.len] {
            let (i, all) = (*i as usize, sides.entry(body.verts[*i as usize]).or_default());
            if !all.contains(&i) { all.push(i) }
        }
        let bright = |i: usize| {
            let p = sheet::uv()[i] * Vec2::new(2.0, 1.0) * N as f32 - 0.5;
            let at = |x: f32, y: f32| { let k = (y.clamp(0.0, N as f32 - 1.0) as usize * N * 2 + x.clamp(0.0, N as f32 * 2.0 - 1.0) as usize) * 4; px[k..k + 3].iter().map(|v| *v as f32).sum::<f32>() / 3.0 };
            let (q, f) = (p.floor(), p - p.floor());
            (at(q.x, q.y) * (1.0 - f.x) + at(q.x + 1.0, q.y) * f.x) * (1.0 - f.y) + (at(q.x, q.y + 1.0) * (1.0 - f.x) + at(q.x + 1.0, q.y + 1.0) * f.x) * f.y
        };
        // The neck's: where the two halves meet.
        let mut out: Vec<f32> = sides.values().filter(|s| s.iter().any(|i| sheet::on_head(*i)) && s.iter().any(|i| !sheet::on_head(*i))).map(|s| {
            let b: Vec<f32> = s.iter().map(|i| bright(*i)).collect();
            b.iter().copied().fold(0.0, f32::max) - b.iter().copied().fold(f32::MAX, f32::min)
        }).collect();
        out.sort_by(|a, b| b.total_cmp(a));
        out
    }

    /// Every part of the face's painting; abs are painted as much as the skin is, whatever that says.
    fn all(s: Settings, k: f32) -> Settings {
        SLIDERS.iter().filter(|id| **id != "abs").fold(s, |s, id| s.with(id, k))
    }

    #[test]
    fn no_edge_shows_where_the_head_meets_the_body() {
        for tone in [0.55, 1.0, 1.35] {
            let plain = Settings::default().with("painted", 1.0).with("tone", tone);
            let of = |s| steps(&picture(&mut Human::new(s)));
            // Ink is left out: its lines are finer than the body's texels, so their edges never fall alike.
            let (was, is) = (of(plain), of(all(plain, 1.0).with("paint_lines", 0.0).with("paint_hatch", 0.0)));
            println!("{tone}: {} places, worst {:?} then {:?}", is.len(), &was[..4], &is[..4]);
            assert!(is.len() > 40 && is[0] < was[0].max(4.0) + 3.0, "{tone}: {:?} after {:?}", &is[..4], &was[..4]);
        }
    }

    /// Every part shows, on the darkest skin and the lightest, and with none there is nothing.
    #[test]
    fn each_part_paints_and_none_of_it_paints_nothing() {
        for (tone, heritage) in [(0.55, "african"), (1.35, "caucasian")] {
            let person = ["african", "asian", "caucasian"].iter().fold(Settings::default(), |s, id| s.with(id, (*id == heritage) as u8 as f32)).with("painted", 1.0).with("tone", tone);
            let mut h = Human::new(person);
            h.dress(&crate::Wear::default().with("hair", "base_undercut").with("brows", "base_brows"));
            let plain = picture(&mut h);
            // (A cartoon's line on the lids is its own, not one of the painting's.)
            h.set(all(person, 1.0).with("paint_all", 0.0).with("toon_lashes", 0.0).with("toon_lid", 0.0).with("toon_lines", 0.0));
            assert!(picture(&mut h) == plain);
            for id in SLIDERS {
                // There are lines only on one who has them.
                let person = if id == "toon_lines" { person.with("wrinkles", 1.0) } else { person };
                h.set(person);
                let plain = picture(&mut h);
                h.set(person.with(id, 1.0));
                let is = picture(&mut h);
                let most = is.iter().zip(&plain).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
                // The darkest has few levels to change: a blush on it is some of those.
                assert!(most > if tone < 1.0 { 3 } else { 8 }, "{id} at {tone}: {most}");
            }
        }
    }

    /// A crisp painting has the same shade with an edge: little of it is
    /// half dark.
    /// Patterns differ, and without patches or marks they make no difference.
    #[test]
    fn shade_has_edges_when_crisp_and_patterns_differ() {
        let person = Settings::default().with("painted", 1.0).with("paint_jaw_shade", 1.0);
        let mut h = Human::new(person);
        h.set(person.with("paint_jaw_shade", 0.0));
        let plain = picture(&mut h);
        // How much of what is shaded is neither light nor dark.
        let between = |px: &[u8]| {
            let by: Vec<i32> = px.iter().zip(&plain).step_by(4).map(|(a, b)| *b as i32 - *a as i32).filter(|d| *d > 3).collect();
            let most = *by.iter().max().unwrap();
            by.iter().filter(|d| **d * 4 > most && **d * 4 < most * 3).count() as f32 / by.len() as f32
        };
        h.set(person);
        let soft = picture(&mut h);
        h.set(person.with("paint_crisp", 1.0));
        let crisp = picture(&mut h);
        println!("{} then {}", between(&soft), between(&crisp));
        assert!(between(&crisp) < 0.5 * between(&soft));
        h.set(person.with("paint_pattern", 0.7));
        assert!(picture(&mut h) == soft);
        for id in ["paint_patches", "paint_marks"] {
            let mut of = |k: f32| { h.set(person.with(id, 1.0).with("paint_pattern", k)); picture(&mut h) };
            assert!(of(0.0) != of(0.7), "{id}");
        }
    }

    /// The skin's own pores come back over a painting, in its colour and in what the light catches.
    #[test]
    fn pores_show_on_painted_skin() {
        let person = Settings::default().with("painted", 1.0);
        let mut h = Human::new(person);
        let was = picture(&mut h);
        let relief = h.model.images[1].as_ref().unwrap().levels[0].2.clone();
        h.set(person.with("pores", 1.0));
        assert!(picture(&mut h) != was && h.model.images[1].as_ref().unwrap().levels[0].2 != relief);
    }

    /// The paint is the same picture on any shape: it lies on the mesh, which carries it.
    #[test]
    fn a_new_shape_carries_the_paint_with_it() {
        let person = all(Settings::default().with("painted", 1.0), 1.0).with("paint_brow_shade", 0.0).with("paint_hair_shade", 0.0);
        let mut h = Human::new(person);
        let was = picture(&mut h);
        h.set(person.with("eye_spacing", 1.0).with("nose_width", 1.0).with("mouth_width", -1.0));
        assert!(picture(&mut h) == was);
    }

    /// Clothes have a slider of their own, and a file from before that means both by the one.
    #[test]
    fn skin_and_clothes_are_painted_apart() {
        let mut h = Human::new(Settings::default().with("painted", 1.0).with("painted_clothes", 1.0));
        h.dress(&crate::Wear::default().with("outer", "base_jacket"));
        let mut of = |s: Settings| {
            h.set(s);
            h.paint();
            h.model.images.iter().skip(crate::body::PICTURES).flatten().map(|t| t.levels[0].2.clone()).collect::<Vec<_>>()
        };
        let both = Settings::default().with("painted", 1.0).with("painted_clothes", 1.0);
        let was = of(both);
        assert!(of(both.with("painted", 0.0)) == was && of(both.with("painted_clothes", 0.0)) != was);
        let old: Settings = serde_json::from_str(r#"{ "painted": 0.8 }"#).unwrap();
        let new: Settings = serde_json::from_str(r#"{ "painted": 0.8, "painted_clothes": 0.0 }"#).unwrap();
        assert_eq!((old.of("painted_clothes"), new.of("painted_clothes")), (0.8, 0.0));
        let again: Settings = serde_json::from_str(&serde_json::to_string(&new).unwrap()).unwrap();
        assert_eq!(again.of("painted_clothes"), 0.0);
    }
}
