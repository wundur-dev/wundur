//! Every wrinkle of a face as a line of its own: where it runs, how deep, wide and long it is.
//!
//! They come with age when that is as it happens (`natural_age`), the first ones around forty, and
//! which of them somebody has, and how they run, is by their `line_pattern`. Each group has its
//! sliders, which also bring lines out on someone young, and any one line can be changed by itself
//! ([`Edits`]). They are pressed into the skin's relief and darker inside; in a drawn style the
//! strongest are inked.

use std::collections::BTreeMap;

use wundur_render::glam::{Vec2, Vec3};

use crate::Settings;
use crate::hairdo::smooth;
use crate::painting::drift;
use crate::sheet::N;

/// Lines that belong together.
pub struct Group {
    pub id: &'static str,
    pub name: &'static str,
    /// What one of them is called.
    pub one: &'static str,
    /// Where its lines are in [`LINES`].
    pub from: usize,
    pub len: usize,
    /// When they begin to show, and when they are all there.
    ages: (f32, f32),
    /// How deep and how wide (to where they are a third as deep) by ninety, in millimetres.
    deep: f32,
    wide: f32,
    /// How many of them everyone gets first, of all there are.
    first: f32,
}

#[rustfmt::skip]
pub const GROUPS: [Group; 9] = [
    Group { id: "forehead", name: "Forehead", one: "Forehead line", from: 0, len: 6, ages: (34.0, 86.0), deep: 1.15, wide: 0.95, first: 2.0 },
    Group { id: "frown", name: "Between the brows", one: "Frown line", from: 6, len: 3, ages: (38.0, 86.0), deep: 1.2, wide: 0.95, first: 1.0 },
    Group { id: "crow", name: "Crow's feet", one: "Crow's foot", from: 9, len: 6, ages: (36.0, 84.0), deep: 0.85, wide: 0.65, first: 2.0 },
    Group { id: "under_eye", name: "Under the eyes", one: "Under-eye line", from: 15, len: 5, ages: (40.0, 86.0), deep: 0.8, wide: 0.7, first: 1.0 },
    Group { id: "fold", name: "Nose to mouth", one: "Nose-to-mouth line", from: 20, len: 3, ages: (32.0, 84.0), deep: 2.2, wide: 1.5, first: 1.0 },
    Group { id: "mouth", name: "Mouth corners", one: "Mouth line", from: 23, len: 4, ages: (46.0, 88.0), deep: 1.5, wide: 1.2, first: 1.0 },
    Group { id: "lip", name: "Lips", one: "Lip line", from: 27, len: 8, ages: (52.0, 90.0), deep: 0.6, wide: 0.5, first: 1.0 },
    Group { id: "neck", name: "Neck", one: "Neck line", from: 35, len: 5, ages: (38.0, 86.0), deep: 1.5, wide: 1.5, first: 1.0 },
    // Anywhere, and there only when put there.
    Group { id: "own", name: "Your own", one: "Line", from: 40, len: 6, ages: (900.0, 901.0), deep: 1.3, wide: 0.9, first: 6.0 },
];

pub const LINES: usize = 46;

/// Thousandths of the head's half in a millimetre, about, on the front of a face.
const UNITS: f32 = 1000.0 / 418.0;
/// Millimetres from one texel of the head's half to the next there.
const TEXEL: f32 = 418.0 / N as f32;
/// The middle of a face on the head's half.
const MID: f32 = 500.0;

/// A line as anyone has it, on the left of the head's half (thousandths of it) from where it
/// begins; those across the middle are whole. `lip`: how much fuller the skin is on one side, out
/// from the middle of the face when above zero.
struct Line {
    at: &'static [[f32; 2]],
    pair: bool,
    lip: f32,
    strong: f32,
}

const fn pair(strong: f32, lip: f32, at: &'static [[f32; 2]]) -> Line {
    Line { at, pair: true, lip, strong }
}

const fn over(strong: f32, at: &'static [[f32; 2]]) -> Line {
    Line { at, pair: false, lip: 0.0, strong }
}

#[rustfmt::skip]
static HEAD: [Line; 41] = [
    // Across the forehead, higher over each brow.
    over(1.0, &[[384.0, 412.0], [418.0, 400.0], [460.0, 401.0], [500.0, 408.0], [540.0, 401.0], [582.0, 400.0], [616.0, 412.0]]),
    over(0.85, &[[396.0, 386.0], [430.0, 376.0], [466.0, 377.0], [500.0, 382.0], [534.0, 377.0], [570.0, 376.0], [604.0, 386.0]]),
    over(0.6, &[[438.0, 426.0], [468.0, 422.0], [500.0, 430.0], [532.0, 422.0], [562.0, 426.0]]),
    over(0.7, &[[410.0, 361.0], [450.0, 353.0], [500.0, 357.0], [550.0, 353.0], [590.0, 361.0]]),
    over(0.45, &[[392.0, 399.0], [414.0, 389.0], [446.0, 389.0], [474.0, 393.0]]),
    over(0.5, &[[436.0, 337.0], [470.0, 332.0], [500.0, 333.0], [530.0, 332.0], [564.0, 337.0]]),
    // Between the brows: up from the nose's root, the outer ones leaning out, and across the root.
    pair(1.0, 0.0, &[[486.0, 474.0], [483.0, 460.0], [480.0, 446.0], [481.0, 430.0]]),
    over(0.7, &[[477.0, 482.0], [489.0, 487.0], [500.0, 488.0], [511.0, 487.0], [523.0, 482.0]]),
    pair(0.55, 0.0, &[[474.0, 462.0], [468.0, 447.0], [466.0, 434.0]]),
    // Out from the eyes' corners.
    pair(1.0, 0.0, &[[353.0, 500.0], [338.0, 504.0], [322.0, 512.0], [310.0, 523.0]]),
    pair(0.9, 0.0, &[[352.0, 491.0], [336.0, 488.0], [318.0, 487.0], [303.0, 490.0]]),
    pair(0.8, 0.0, &[[357.0, 508.0], [346.0, 517.0], [334.0, 530.0], [327.0, 545.0]]),
    pair(0.75, 0.0, &[[354.0, 482.0], [340.0, 473.0], [325.0, 466.0], [311.0, 464.0]]),
    pair(0.5, 0.0, &[[340.0, 497.0], [325.0, 499.0], [308.0, 505.0], [298.0, 512.0]]),
    pair(0.5, 0.0, &[[366.0, 517.0], [358.0, 529.0], [352.0, 543.0]]),
    // Under the eyes: from the inner corner round the bag, and finer ones on it.
    pair(1.0, 0.5, &[[453.0, 512.0], [444.0, 528.0], [429.0, 540.0], [408.0, 545.0], [388.0, 541.0]]),
    pair(0.6, 0.0, &[[444.0, 514.0], [428.0, 522.0], [408.0, 525.0], [386.0, 521.0], [370.0, 512.0]]),
    pair(0.5, 0.0, &[[434.0, 526.0], [414.0, 532.0], [392.0, 531.0], [372.0, 524.0]]),
    pair(0.5, 0.0, &[[404.0, 551.0], [384.0, 553.0], [364.0, 548.0], [348.0, 552.0]]),
    pair(0.4, 0.0, &[[418.0, 518.0], [398.0, 518.0], [378.0, 511.0]]),
    // From the nose's wings round the mouth, and out on the cheeks.
    pair(1.0, 1.0, &[[456.0, 572.0], [446.0, 588.0], [432.0, 608.0], [420.0, 632.0], [413.0, 656.0], [410.0, 680.0]]),
    pair(0.5, 0.6, &[[404.0, 612.0], [390.0, 636.0], [381.0, 662.0], [379.0, 692.0]]),
    pair(0.35, 0.3, &[[374.0, 622.0], [360.0, 650.0], [353.0, 682.0], [355.0, 712.0]]),
    // Down from the mouth's corners, under the lower lip, and beside them.
    pair(1.0, 0.7, &[[450.0, 678.0], [441.0, 692.0], [436.0, 710.0], [437.0, 732.0]]),
    over(0.55, &[[462.0, 716.0], [480.0, 722.0], [500.0, 724.0], [520.0, 722.0], [538.0, 716.0]]),
    pair(0.5, 0.0, &[[426.0, 694.0], [418.0, 710.0], [415.0, 730.0], [420.0, 748.0]]),
    pair(0.4, 0.0, &[[404.0, 700.0], [396.0, 720.0], [396.0, 742.0]]),
    // Up from the upper lip, and down from the lower one.
    pair(1.0, 0.0, &[[476.0, 643.0], [475.0, 633.0], [472.0, 621.0]]),
    pair(0.9, 0.0, &[[463.0, 650.0], [460.0, 640.0], [456.0, 629.0]]),
    pair(0.7, 0.0, &[[487.0, 641.0], [487.0, 632.0], [486.0, 623.0]]),
    pair(0.8, 0.0, &[[469.0, 646.0], [466.0, 637.0], [464.0, 628.0]]),
    pair(0.7, 0.0, &[[455.0, 657.0], [449.0, 648.0], [445.0, 638.0]]),
    pair(0.7, 0.0, &[[478.0, 704.0], [477.0, 712.0], [474.0, 720.0]]),
    pair(0.6, 0.0, &[[464.0, 699.0], [460.0, 708.0], [457.0, 716.0]]),
    pair(0.5, 0.0, &[[490.0, 706.0], [490.0, 713.0], [489.0, 720.0]]),
    // One's own begin on the cheeks.
    pair(1.0, 0.0, &[[414.0, 584.0], [396.0, 588.0], [378.0, 590.0], [360.0, 588.0]]),
    pair(1.0, 0.0, &[[414.0, 594.0], [396.0, 598.0], [378.0, 600.0], [360.0, 598.0]]),
    pair(1.0, 0.0, &[[414.0, 604.0], [396.0, 608.0], [378.0, 610.0], [360.0, 608.0]]),
    pair(1.0, 0.0, &[[414.0, 614.0], [396.0, 618.0], [378.0, 620.0], [360.0, 618.0]]),
    pair(1.0, 0.0, &[[414.0, 624.0], [396.0, 628.0], [378.0, 630.0], [360.0, 628.0]]),
    pair(1.0, 0.0, &[[414.0, 634.0], [396.0, 638.0], [378.0, 640.0], [360.0, 638.0]]),
];

/// How high each of the neck's lines is in front on a body as people have it (decimetres), how
/// strong, and how far round it goes.
const NECK: [[f32; 3]; 5] = [[5.86, 1.0, 0.6], [5.62, 0.85, 0.66], [6.0, 0.55, 0.42], [5.74, 0.5, 0.36], [5.48, 0.6, 0.5]];
const NECK_FROM: usize = 35;

/// The group a line is of.
pub fn group(line: usize) -> &'static Group {
    GROUPS.iter().find(|g| (g.from..g.from + g.len).contains(&line)).expect("every line is of a group")
}

/// A line's name in a file: `forehead_2`.
pub fn id(line: usize) -> String {
    let g = group(line);
    format!("{}_{}", g.id, line - g.from + 1)
}

/// What a line is called to people: "Forehead line 2".
pub fn name(line: usize) -> String {
    let g = group(line);
    format!("{} {}", g.one, line - g.from + 1)
}

pub fn find(id: &str) -> Option<usize> {
    let (g, n) = id.rsplit_once('_')?;
    let (g, n) = (GROUPS.iter().find(|x| x.id == g)?, n.parse::<usize>().ok()?);
    (1..=g.len).contains(&n).then(|| g.from + n - 1)
}

/// Whether there is one on each side of the face.
pub fn paired(line: usize) -> bool {
    head(line).is_some_and(|l| l.pair)
}

fn head(line: usize) -> Option<&'static Line> {
    match line {
        l if l < NECK_FROM => Some(&HEAD[l]),
        l if l < NECK_FROM + NECK.len() => None,
        l => HEAD.get(l - NECK.len()),
    }
}

/// What can be changed on a line.
pub struct What {
    pub id: &'static str,
    pub label: &'static str,
    pub far: f32,
}

const fn what(id: &'static str, label: &'static str, far: f32) -> What {
    What { id, label, far }
}

/// All go from less than nothing to more: at 0 it is as it would be.
pub const WHATS: [What; 8] = [
    what("depth", "Gone / deep", 1.0), what("width", "Fine / wide", 1.0), what("length", "Short / long", 1.0),
    // Millimetres and degrees.
    what("up", "Down / up (mm)", 100.0), what("out", "In / out (mm)", 100.0), what("turn", "Turned", 90.0),
    what("bend", "Bent down / up", 1.0), what("side", "Only their right / left", 1.0),
];

/// What was changed on single lines, in [`WHATS`]' order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Edits([[f32; WHATS.len()]; LINES]);

impl Default for Edits {
    fn default() -> Self {
        Edits([[0.0; WHATS.len()]; LINES])
    }
}

impl Edits {
    pub fn is_none(&self) -> bool {
        *self == Edits::default()
    }

    pub fn of(&self, line: usize, what: &str) -> f32 {
        WHATS.iter().position(|w| w.id == what).map_or(0.0, |w| self.0[line][w])
    }

    /// Change one thing on a line, by their names. Whether there are such.
    pub fn set(&mut self, line: &str, what: &str, v: f32) -> bool {
        let (Some(l), Some(w)) = (find(line), WHATS.iter().position(|w| w.id == what)) else { return false };
        let far = WHATS[w].far;
        self.0[l][w] = if v.is_finite() { (v.clamp(-far, far) * 1000.0).round() / 1000.0 } else { 0.0 };
        true
    }

    /// Have a line as it would be again.
    pub fn clear(&mut self, line: usize) {
        self.0[line] = [0.0; WHATS.len()];
    }

    /// The first line of one's own that isn't there yet.
    pub fn spare(&self) -> Option<usize> {
        (LINES - 6..LINES).find(|l| self.of(*l, "depth") <= 0.0)
    }

    pub fn is_changed(&self, line: usize) -> bool {
        self.0[line] != [0.0; WHATS.len()]
    }

    pub(crate) fn told(&self) -> BTreeMap<String, BTreeMap<&'static str, f32>> {
        (0..LINES).filter(|l| self.is_changed(*l)).map(|l| (id(l), WHATS.iter().zip(self.0[l]).filter(|w| w.1 != 0.0).map(|(w, v)| (w.id, v)).collect())).collect()
    }
}

/// How one group is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Ways {
    /// How much of it there is by age, or for its slider.
    much: f32,
    wide: f32,
    long: f32,
    many: f32,
    apart: f32,
    wavy: f32,
    broken: f32,
}

/// All that says how someone's wrinkles look.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Creases {
    ways: [Ways; GROUPS.len()],
    height: f32,
    arch: f32,
    pattern: u32,
    edits: Edits,
    /// How strongly the main ones are inked, and how far they are painted rather than pressed.
    ink: f32,
    painted: f32,
}

impl Creases {
    /// None when somebody has no wrinkle.
    pub fn of(s: &Settings) -> Option<Creases> {
        let (natural, age) = (s.of("natural_age"), s.of("age"));
        let ways = GROUPS.map(|g| {
            if g.id == "own" {
                return Ways::default();
            }
            let of = |what: &str| s.get(&format!("{}_lines_{what}", g.id)).unwrap_or(0.0);
            let base = natural * (smooth(g.ages.0, g.ages.1, age) + s.of("wrinkles")).clamp(0.0, 1.4);
            let d = of("depth");
            Ways { much: base * (1.0 + d.min(0.0)) + d.max(0.0), wide: of("width"), long: of("length"), many: of("many"), apart: of("apart"), wavy: of("wavy"), broken: of("broken") }
        });
        let out = Creases { ways, height: s.of("forehead_lines_height"), arch: s.of("forehead_lines_arch"), pattern: s.of("line_pattern").round() as u32, edits: *s.creases(), ink: s.of("toon_lines").max(0.7 * s.of("ink") * s.of("outline").min(1.0).sqrt()), painted: s.of("painted").max(0.8 * s.of("toon_flat")) };
        (0..LINES).any(|l| out.much(l) > 0.0).then_some(out)
    }

    /// How much of a line there is: the first of a group come first.
    pub fn much(&self, line: usize) -> f32 {
        let g = group(line);
        let w = &self.ways[GROUPS.iter().position(|x| x.id == g.id).expect("it is one of them")];
        let own = self.edits.of(line, "depth");
        let all = g.len as f32;
        let there = g.first + (all - g.first) * (w.much * 1.15 - 0.15).clamp(0.0, 1.0) + w.many * all * 0.6;
        let there = (there - (line - g.from) as f32).clamp(0.0, 1.0);
        w.much * there * (1.0 + own.min(0.0)) + own.max(0.0)
    }
}

/// One line as it is drawn.
struct Drawn {
    line: usize,
    /// Its places (texels) with how far along each is, 0 to 1.
    at: Vec<Vec2>,
    /// How deep it is (millimetres) and how wide (texels), and which side is fuller.
    deep: f32,
    wide: f32,
    lip: f32,
    much: f32,
    broken: f32,
    seed: f32,
}

/// What wrinkles do to a texel: how high it is (millimetres), how dark, and how inked.
type Felt = [f32; 3];

/// A piece of the picture with wrinkles on it.
struct Piece {
    /// Its first texel on the whole picture, and how wide and high it is.
    at: [usize; 2],
    size: [usize; 2],
    px: Vec<Felt>,
    /// Millimetres to the next texel.
    texel: f32,
}

pub struct Pressed(Vec<Piece>);

/// Between -1 and 1, the same for the same.
fn chance(a: f32, b: f32) -> f32 {
    let p = Vec3::new(a * 7.31 + 0.37, b * 3.17 + 0.61, 0.5);
    (drift(p, 91) * 1.6).clamp(-1.0, 1.0)
}

/// How deep a line is at `t` of its length: nothing at its ends, and with weaker stretches.
fn along(t: f32, broken: f32, seed: f32) -> f32 {
    let ends = smooth(0.0, 0.36, t) * smooth(1.0, 0.6, t);
    let n = 0.5 + 0.5 * chance(seed, t * 1.7 + seed);
    ends * (1.0 - broken * smooth(0.62, 0.3, n)) * (0.85 + 0.15 * chance(seed + 5.0, t * 3.1))
}

/// Height, dark and ink across a line: `d` is how far off it is, in its widths.
fn across(d: f32, lip: f32, deep: f32, much: f32, ink: f32) -> Felt {
    let a = d.abs();
    let hole = (-d * d).exp();
    // The skin it folds stands up beside it, more where it hangs.
    let beside = |k: f32| (-((a - 2.1) / 1.25 * k).powi(2)).exp();
    let full = 0.3 * beside(1.0) * (1.0 - 0.6 * lip.abs()) + if d * lip > 0.0 { 0.3 * lip.abs() * smooth(0.8, 2.6, a) * smooth(6.0, 2.6, a) } else { 0.0 };
    [deep * (full - hole), much * (0.8 * (-(d * 1.15).powi(2)).exp() + 0.2 * (-(d * 0.4).powi(2)).exp()), ink * smooth(0.95, 0.6, a)]
}

impl Drawn {
    fn bounds(&self) -> [Vec2; 2] {
        let r = Vec2::splat(self.wide * 6.0 + 2.0);
        let (lo, hi) = self.at.iter().fold((Vec2::MAX, Vec2::MIN), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
        [lo - r, hi + r]
    }

    fn felt(&self, p: Vec2, ink: f32) -> Felt {
        let (mut best, mut found) = (f32::MAX, (0.0, 0.0));
        let n = (self.at.len() - 1) as f32;
        for (i, w) in self.at.windows(2).enumerate() {
            let ab = w[1] - w[0];
            let t = ((p - w[0]).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
            let off = p - (w[0] + ab * t);
            let d = off.length_squared();
            if d < best {
                (best, found) = (d, ((i as f32 + t) / n, off.perp_dot(ab).signum()));
            }
        }
        let (t, side) = found;
        let k = along(t, self.broken, self.seed);
        let wide = self.wide * (0.55 + 0.45 * k);
        let d = best.sqrt() / wide;
        if k <= 0.0 || d > 6.0 {
            return [0.0; 3];
        }
        across(d * side, self.lip, self.deep * k, self.much.min(1.3) * k, ink * smooth(0.3, 0.9, self.much) * smooth(0.12, 0.5, k))
    }
}

impl Creases {
    /// A line's places on the head's half (texels), on the left or the right.
    fn run(&self, line: usize, right: bool) -> Option<Drawn> {
        let l = head(line)?;
        let much = self.much(line) * if l.pair { 1.0 - (self.edits.of(line, "side") * if right { 1.0 } else { -1.0 }).max(0.0) } else { 1.0 };
        if much <= 0.004 {
            return None;
        }
        let g = group(line);
        let w = &self.ways[GROUPS.iter().position(|x| x.id == g.id).expect("it is one of them")];
        let own = |what: &str| self.edits.of(line, what);
        // One's own lines lie as they were put.
        let varied = if g.id == "own" { 0.0 } else { 1.0 };
        let seed = self.pattern as f32 * 5.0 + line as f32 * 1.37 + if right { 0.71 } else { 0.0 };
        // Both sides differ less from each other than people do.
        let both = self.pattern as f32 * 5.0 + line as f32 * 1.37;
        let luck = |k: f32| varied * (0.7 * chance(both, k) + 0.3 * chance(seed, k + 20.0));
        let raw: Vec<Vec2> = l.at.iter().map(|p| Vec2::from(*p)).collect();
        let mid = |of: &[Vec2]| of.iter().sum::<Vec2>() / of.len() as f32;
        let home = mid(&raw);
        // Apart: from the middle of the group.
        let peers: Vec<Vec2> = (g.from..g.from + g.len).filter_map(head).map(|l| mid(&l.at.iter().map(|p| Vec2::from(*p)).collect::<Vec<_>>())).collect();
        let hub = mid(&peers);
        let mut shift = (home - hub) * w.apart * 0.55;
        if g.id == "forehead" {
            shift.x = 0.0;
            shift.y -= self.height * 34.0;
        }
        shift += Vec2::new(luck(1.0), luck(2.0)) * if l.at.len() > 4 && !l.pair { Vec2::new(16.0, 5.0) } else { Vec2::new(3.0, 3.5) };
        shift += Vec2::new(-own("out"), -own("up")) * UNITS;
        let long = (1.0 + 0.22 * luck(3.0)) * scaled(w.long, 1.7) * scaled(own("length"), 2.2);
        let turn = Vec2::from_angle((own("turn") + 5.0 * luck(4.0)).to_radians());
        // Creases that begin at a corner stay there when they grow.
        let anchor = if matches!(g.id, "crow" | "lip" | "fold") { raw[0] } else { home };
        let size = raw.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>();
        let arch = if g.id == "forehead" { self.arch } else { 0.0 };
        let at: Vec<Vec2> = (0..=28).map(|i| {
            let t = i as f32 / 28.0;
            let x = t * (raw.len() - 1) as f32;
            let k = (x as usize).min(raw.len() - 2);
            let get = |k: isize| raw[k.clamp(0, raw.len() as isize - 1) as usize];
            let (a, b, c, d, u) = (get(k as isize - 1), get(k as isize), get(k as isize + 1), get(k as isize + 2), x - k as f32);
            let p = (b * 2.0 + (c - a) * u + (a * 2.0 - b * 5.0 + c * 4.0 - d) * u * u + (b * 3.0 - a - c * 3.0 + d) * u * u * u) * 0.5;
            let way = (c - b).normalize_or(Vec2::X);
            let wave = varied * (0.35 + 0.35 * w.wavy.min(0.0) + 2.2 * w.wavy.max(0.0)) * size.min(120.0) * 0.022 * (chance(both + 3.0, t * 2.3) + 0.45 * chance(seed + 9.0, t * 5.1));
            let bow = (1.0 - (2.0 * t - 1.0).powi(2)) * (0.22 * own("bend") * size);
            let p = p + way.perp() * wave;
            let p = anchor + turn.rotate((p - anchor) * long) - Vec2::Y * (bow + arch * 14.0 * (1.0 - ((p.x - MID) / 110.0).powi(2)));
            let p = p + shift;
            (if right { Vec2::new(2.0 * MID - p.x, p.y) } else { p }) * N as f32 / 1000.0
        }).collect();
        // Which side is out from the middle turns round with the line on the other half.
        let lip = l.lip * if right { -1.0 } else { 1.0 };
        let deep = g.deep * l.strong * (1.0 + 0.28 * luck(5.0)) * much * (1.0 - 0.5 * self.painted);
        let wide = g.wide * (0.75 + 0.25 * l.strong) * (0.75 + 0.25 * much.min(1.4)) * scaled(w.wide, 2.2) * scaled(own("width"), 2.4) * (1.0 + 0.2 * luck(6.0)) / TEXEL;
        Some(Drawn { line, at, deep, wide, lip, much: much * (0.55 + 0.45 * l.strong), broken: (varied * (0.35 + 0.15 * luck(7.0)) + w.broken * 0.9).clamp(0.0, 1.0), seed })
    }

    fn drawn(&self) -> Vec<Drawn> {
        (0..LINES).flat_map(|l| [Some(false), paired(l).then_some(true)].into_iter().flatten().filter_map(move |r| self.run(l, r))).collect()
    }

    /// Which line is there or nearest, for a place on the whole of the skin's picture (0 to 1).
    pub fn nearest(&self, uv: Vec2) -> Option<usize> {
        let p = Vec2::new(uv.x * 2.0 - 1.0, uv.y) * N as f32;
        let far = |d: &Drawn| d.at.windows(2).map(|w| {
            let ab = w[1] - w[0];
            p.distance(w[0] + ab * ((p - w[0]).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0))
        }).fold(f32::MAX, f32::min);
        self.drawn().iter().map(|d| (far(d), d.line)).filter(|d| d.0 < 4.0 / TEXEL).min_by(|a, b| a.0.total_cmp(&b.0)).map(|d| d.1)
    }

    /// The middle of a line on the whole of the skin's picture (0 to 1). None round the neck.
    pub fn middle(&self, line: usize) -> Option<Vec2> {
        let d = self.run(line, false).or_else(|| paired(line).then(|| self.run(line, true)).flatten())?;
        let p = d.at[d.at.len() / 2] / N as f32;
        Some(Vec2::new(p.x * 0.5 + 0.5, p.y))
    }

    /// Work out what they do to the skin's pictures.
    pub fn press(&self) -> Pressed {
        let lines = self.drawn();
        let mut out = vec![];
        // Lines near each other are laid as one piece, as they add up.
        let n = N as f32;
        let zones: [[Vec2; 2]; 3] = [[Vec2::ZERO, Vec2::new(n, n * 0.452)], [Vec2::new(0.0, n * 0.452), Vec2::new(n, n * 0.6)], [Vec2::new(0.0, n * 0.6), Vec2::new(n, n * 0.88)]];
        let boxes: Vec<[Vec2; 2]> = lines.iter().map(Drawn::bounds).collect();
        for z in zones {
            let (lo, hi) = boxes.iter().filter(|b| b[0].cmplt(z[1]).all() && b[1].cmpgt(z[0]).all()).fold((Vec2::MAX, Vec2::MIN), |(lo, hi), b| (lo.min(b[0].max(z[0])), hi.max(b[1].min(z[1]))));
            if lo.x >= hi.x || lo.y >= hi.y {
                continue;
            }
            let (lo, hi) = ([lo.x as usize, lo.y as usize], [(hi.x.ceil() as usize).min(N), (hi.y.ceil() as usize).min(N)]);
            out.push(piece(lo, hi, true, TEXEL, &|p| {
                let mut f = [0.0; 3];
                for (l, b) in lines.iter().zip(&boxes).filter(|x| p.cmpge(x.1[0]).all() && p.cmple(x.1[1]).all()) {
                    add(&mut f, l.felt(p, self.ink));
                    let _ = b;
                }
                f
            }));
        }
        out.extend(self.neck());
        Pressed(out)
    }

    /// Lines round the neck are by where they are on it: it is on both halves.
    fn neck(&self) -> Vec<Piece> {
        let g = group(NECK_FROM);
        let w = &self.ways[GROUPS.iter().position(|x| x.id == g.id).expect("it is one of them")];
        let own = |i: usize, what: &str| self.edits.of(NECK_FROM + i, what);
        let rings: Vec<[f32; 8]> = NECK.iter().enumerate().filter_map(|(i, [y, strong, round])| {
            let much = self.much(NECK_FROM + i);
            let seed = self.pattern as f32 * 5.0 + 60.0 + i as f32 * 2.3;
            let luck = |k: f32| chance(seed, k);
            let high = y + (y - 5.74) * w.apart * 0.5 + 0.035 * luck(1.0) + own(i, "up") * 0.01;
            (much > 0.004).then(|| [high, g.deep * strong * much * (1.0 + 0.25 * luck(2.0)) * (1.0 - 0.5 * self.painted), g.wide * scaled(w.wide, 2.2) * scaled(own(i, "width"), 2.4) * 0.01, round * (1.0 + 0.15 * luck(3.0)) * scaled(w.long, 1.7) * scaled(own(i, "length"), 2.2), seed, much * strong, own(i, "turn").to_radians().tan() * 0.6, 0.1 * own(i, "bend")])
        }).collect();
        if rings.is_empty() {
            return vec![];
        }
        let wavy = 0.4 + 0.4 * w.wavy.min(0.0) + 1.8 * w.wavy.max(0.0);
        let broken = (0.3 + 0.9 * w.broken).clamp(0.0, 1.0);
        let at = |p: Vec3| {
            let mut f = [0.0; 3];
            if p.z < 0.1 || p.y < 4.9 || p.y > 6.5 {
                return f;
            }
            for [y, deep, wide, round, seed, much, turn, bend] in &rings {
                let x = p.x / round;
                if x.abs() >= 1.0 {
                    continue;
                }
                // Higher to the sides.
                let line = y + 0.22 * p.x * p.x + turn * p.x + bend * (1.0 - x * x) + 0.022 * wavy * (chance(seed + 1.0, p.x * 1.6) + 0.25 * chance(seed + 2.0, p.x * 5.0));
                let k = along(x * 0.5 + 0.5, broken, *seed);
                let d = (p.y - line) / (wide * (0.55 + 0.45 * k));
                if k > 0.0 && d.abs() < 6.0 {
                    add(&mut f, across(d, 0.0, deep * k, 0.55 * much.min(1.3) * k, self.ink * 0.8 * smooth(0.3, 0.9, *much) * smooth(0.12, 0.5, k)));
                }
            }
            f
        };
        crate::painting::laid_by_place(&|p| at(p)[1] > 0.0).into_iter().map(|(head, lo, hi, texel, place)| piece(lo, hi, head, texel, &|p| place(p).map_or([0.0; 3], at))).collect()
    }
}

/// From `1 / by` at -1 to `by` at 1.
fn scaled(v: f32, by: f32) -> f32 {
    by.powf(v)
}

fn add(f: &mut Felt, by: Felt) {
    f[0] += by[0];
    f[1] = f[1].max(by[1]);
    f[2] = f[2].max(by[2]);
}

fn piece(lo: [usize; 2], hi: [usize; 2], head: bool, texel: f32, f: &(dyn Fn(Vec2) -> Felt + Sync)) -> Piece {
    let size = [hi[0] - lo[0], hi[1] - lo[1]];
    let mut px = vec![[0.0; 3]; size[0] * size[1]];
    let rows = size[1].div_ceil(8).max(1);
    std::thread::scope(|s| {
        for (part, px) in px.chunks_mut(rows * size[0]).enumerate() {
            s.spawn(move || {
                for (i, v) in px.iter_mut().enumerate() {
                    *v = f(Vec2::new((lo[0] + i % size[0]) as f32 + 0.5, (lo[1] + part * rows + i / size[0]) as f32 + 0.5));
                }
            });
        }
    });
    Piece { at: [lo[0] + if head { N } else { 0 }, lo[1]], size, px, texel }
}

impl Pressed {
    fn each(&self, mut f: impl FnMut(usize, &Piece, usize)) {
        for p in &self.0 {
            for i in 0..p.px.len() {
                f((p.at[1] + i / p.size[0]) * N * 2 + p.at[0] + i % p.size[0], p, i);
            }
        }
    }

    /// Darken the skin's colour in them, as much as `skin` has it at each texel.
    pub fn color(&self, px: &mut [u8], painted: f32, skin: impl Fn(usize) -> f32) {
        let px = px.as_chunks_mut::<4>().0;
        self.each(|at, p, i| {
            let [_, dark, ink] = p.px[i];
            if dark <= 0.002 && ink <= 0.002 {
                return;
            }
            let k = skin(at);
            let (dark, ink) = ((dark * (0.8 + 0.5 * painted)).min(1.3) * k, ink * k);
            for (c, (d, i)) in [(0.24, 0.6), (0.36, 0.74), (0.4, 0.78)].into_iter().enumerate() {
                px[at][c] = (px[at][c] as f32 * (1.0 - d * dark) * (1.0 - i * ink)) as u8;
            }
        });
    }

    /// Press them into its relief.
    pub fn relief(&self, px: &mut [u8], skin: impl Fn(usize) -> f32) {
        let px = px.as_chunks_mut::<4>().0;
        self.each(|at, p, i| {
            let (w, h) = (p.size[0], p.size[1]);
            let (x, y) = (i % w, i / w);
            let high = |x: usize, y: usize| p.px[y * w + x][0];
            let slope = Vec2::new(high((x + 1).min(w - 1), y) - high(x.saturating_sub(1), y), high(x, y.saturating_sub(1)) - high(x, (y + 1).min(h - 1))) / (2.0 * p.texel);
            if slope.length_squared() < 1e-6 {
                return;
            }
            let v = Vec3::new(px[at][0] as f32, px[at][1] as f32, px[at][2] as f32) / 127.5 - 1.0;
            let to = (Vec2::new(v.x, v.y) / v.z.max(0.1) - slope * skin(at)).clamp_length_max(2.5);
            let b = (to.extend(1.0).normalize() * 0.5 + 0.5) * 255.0;
            (px[at][0], px[at][1], px[at][2]) = (b.x.round() as u8, b.y.round() as u8, b.z.round() as u8);
        });
    }

    /// And less light gets into them, on a picture `w` texels wide.
    pub fn shade(&self, px: &mut [u8], w: usize, skin: impl Fn(usize) -> f32) {
        let k = N * 2 / w;
        let px = px.as_chunks_mut::<4>().0;
        self.each(|at, p, i| {
            let (x, y) = (at % (N * 2), at / (N * 2));
            if x % k == 0 && y % k == 0 && p.px[i][1] > 0.0 {
                let to = &mut px[y / k * w + x / k][0];
                *to = (*to as f32 * (1.0 - (0.45 * p.px[i][1] * skin(at)).min(0.6))) as u8;
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::CharacterDoc;

    fn old(age: f32) -> Settings {
        Settings::default().with("natural_age", 1.0).with("age", age)
    }

    #[test]
    fn they_come_with_age_and_only_where_that_is_wanted() {
        assert!(Creases::of(&Settings::default().with("age", 90.0).with("wrinkles", 1.0)).is_none());
        assert!(Creases::of(&old(28.0)).is_none());
        let count = |s: &Settings| Creases::of(s).map_or(0, |c| c.drawn().len());
        let n = [45.0, 60.0, 75.0, 90.0].map(|a| count(&old(a)));
        assert!(n[0] > 0 && n.windows(2).all(|w| w[0] < w[1]), "{n:?}");
        // A group's own slider brings its lines out on someone young, and takes them from someone old.
        assert!(count(&old(25.0).with("crow_lines_depth", 0.7)) > 2);
        let no = Creases::of(&GROUPS.iter().filter(|g| g.id != "own").fold(old(90.0), |s, g| s.with(&format!("{}_lines_depth", g.id), -1.0)));
        assert!(no.is_none());
    }

    #[test]
    fn every_line_has_a_name_and_a_place() {
        for l in 0..LINES {
            assert_eq!(find(&id(l)), Some(l));
        }
        assert!(find("forehead_0").is_none() && find("forehead_7").is_none() && find("chin_1").is_none());
        assert_eq!(GROUPS.iter().map(|g| g.len).sum::<usize>(), LINES);
        // Where one is, it is the nearest, on both sides.
        let c = Creases::of(&old(90.0).with("line_pattern", 8.0)).unwrap();
        for l in ["forehead_1", "frown_1", "crow_1", "fold_1", "mouth_1"].map(|n| find(n).unwrap()) {
            let at = c.middle(l).unwrap();
            assert_eq!(c.nearest(at), Some(l), "{}", id(l));
            if paired(l) {
                assert_eq!(c.nearest(Vec2::new(1.5 - at.x, at.y)).map(|x| group(x).id), Some(group(l).id));
            }
        }
    }

    #[test]
    fn one_line_is_changed_alone_and_kept_in_the_file() {
        let mut s = old(80.0);
        let l = find("forehead_1").unwrap();
        let before = Creases::of(&s).unwrap().run(l, false).unwrap();
        for (what, v) in [("depth", 0.5), ("width", 1.0), ("up", 5.0), ("turn", 400.0)] {
            assert!(s.creases_mut().set("forehead_1", what, v));
        }
        assert!(!s.creases_mut().set("forehead_1", "color", 1.0) && !s.creases_mut().set("nose_1", "depth", 1.0));
        assert_eq!(s.creases().of(l, "turn"), 90.0);
        s.creases_mut().set("forehead_1", "turn", 0.0);
        let now = Creases::of(&s).unwrap().run(l, false).unwrap();
        assert!(now.deep > before.deep * 1.2 && now.wide > before.wide * 2.0 && now.at[14].y < before.at[14].y - 4.0);
        let other = find("forehead_2").unwrap();
        assert_eq!(Creases::of(&s).unwrap().run(other, false).unwrap().at, Creases::of(&old(80.0)).unwrap().run(other, false).unwrap().at);
        let doc = CharacterDoc { settings: s, ..CharacterDoc::default() };
        let text = serde_json::to_string(&doc).unwrap();
        assert!(text.contains(r#""creases":{"forehead_1":{"depth":0.5,"up":5.0,"width":1.0}}"#), "{text}");
        assert_eq!(CharacterDoc::parse(&text).unwrap(), doc);
        assert!(!serde_json::to_string(&CharacterDoc::default()).unwrap().contains("creases"));
        // Gone, and on one side alone.
        s.creases_mut().set("forehead_1", "depth", -1.0);
        s.creases_mut().set("fold_1", "side", 1.0);
        let c = Creases::of(&s).unwrap();
        assert!(c.run(l, false).is_none() && c.run(find("fold_1").unwrap(), true).is_none() && c.run(find("fold_1").unwrap(), false).is_some());
    }

    #[test]
    fn people_have_different_ones() {
        let at = |p: f32| Creases::of(&old(80.0).with("line_pattern", p)).unwrap().run(0, false).unwrap().at;
        assert!(at(1.0) == at(1.0) && at(1.0).iter().zip(at(2.0)).any(|(a, b)| a.distance(b) > 4.0));
    }

    #[test]
    fn they_are_dark_and_pressed_in() {
        let p = Creases::of(&old(90.0)).unwrap().press();
        let (mut color, mut relief) = (vec![200u8; N * N * 8], [128, 128, 255, 255].repeat(N * N * 2));
        p.color(&mut color, 0.0, |_| 1.0);
        p.relief(&mut relief, |_| 1.0);
        let dark = color.as_chunks::<4>().0.iter().filter(|c| c[1] < 170).count();
        let steep = relief.as_chunks::<4>().0.iter().filter(|c| c[2] < 230).count();
        assert!(dark > 3000 && steep > 3000 && dark < N * N / 20, "{dark} {steep}");
    }
}
