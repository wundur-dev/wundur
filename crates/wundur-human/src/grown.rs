//! Hair that is grown: a smooth cap over the scalp, its strands painted the way it is combed and
//! its edge fading out, and sheets and broad locks laid over it in order from the parting or the
//! crown. Each of [`KINDS`] is a [`Style`], which its sliders ([`Asked`]) change.

use std::sync::{Arc, Mutex, OnceLock};

use wundur_render::glam::{Vec2, Vec3};

use crate::data::Body;
use crate::hairdo::{MIDDLE, Made, Skull, hash, round, smooth};
use crate::wear::Under;

#[derive(Clone, Debug)]
pub(crate) struct Style {
    /// Where it is parted (tenths of a metre to their left), if it is.
    pub part: Option<f32>,
    /// The way it is combed on top: to the side it falls to, and forward; and the sides, back.
    pub across: f32,
    pub forward: f32,
    pub back: f32,
    /// How far the cap stands off the head on top and at the sides, and how much further in front.
    pub top: f32,
    pub sides: f32,
    pub quiff: f32,
    /// Without a parting, which way the front is combed: to their right (-1) or left (1).
    pub lean: f32,
    /// How far what lies over the forehead comes down it, 0 to 1.
    pub fringe: f32,
    /// How far up the sides and the back are cut close, 0 to 1 ([`FADED`]).
    pub high: f32,
    /// How soft its edge is over the forehead, and over the ears and the neck, in degrees.
    pub fade: f32,
    pub taper: f32,
    /// And down the neck.
    pub nape: f32,
    /// How light and dark the strands are.
    pub stripes: f32,
    /// How many columns and rows the cap has.
    pub cap: (usize, usize),
    /// Its locks are whole to their ends, not hair by hair.
    pub solid: bool,
    /// How sharp the edge of the dark under it is, 0 to 1.
    pub crisp: f32,
    pub groups: Vec<Group>,
    /// How far it is strands on many narrow strips, 0 to 1, not a few broad shapes.
    pub real: f32,
    /// Grown hair by hair instead ([`crate::groom`]).
    pub groom: Option<crate::groom::Cut>,
}

/// Locks side by side.
#[derive(Clone, Debug)]
pub(crate) struct Group {
    /// How many, and round the head from where to where they come down (degrees to their left).
    pub n: usize,
    pub from: f32,
    pub to: f32,
    pub along: usize,
    pub over: usize,
    /// They begin along the parting (0) or at the crown (1), and so far along the way from there.
    pub crown: f32,
    pub start: f32,
    /// They end lying on the head this high (degrees), or hang to so far below its middle.
    pub low: Option<f32>,
    pub level: f32,
    /// How far off the head they are over the top and at the sides.
    pub top: f32,
    pub side: f32,
    /// How wide each is to the room it has, how thick, and how much of it is its point.
    pub wide: f32,
    pub thick: f32,
    pub point: f32,
    /// How uneven the ends are, and how far they draw together over the shoulders, to which way
    /// round (degrees from the front).
    pub uneven: f32,
    pub gather: f32,
    pub toward: f32,
    /// How close it lies beside the face, of how far off it is elsewhere, and how much longer it is
    /// down the middle of the back.
    pub face: f32,
    pub vee: f32,
    /// How far the hem of a sheet goes up and down, how far the part beside the face is tucked
    /// back as it goes down (degrees), and how close it comes to the neck below the head.
    pub hem: f32,
    pub tuck: f32,
    pub rest: f32,
    /// How far what hangs beside the face comes in to the cheek, in front of the ears.
    pub hug: f32,
    /// Short tufts all over instead, this long, above `low`; how far they point every way
    /// (degrees) and how far they rise.
    pub tuft: f32,
    pub spread: f32,
    pub raise: f32,
    /// Ends turned in (-) or out, and off the head.
    pub flick: f32,
    pub wave: f32,
    pub length: f32,
    /// Long hair: it goes before or behind the shoulders, this far off the body there (0: it is
    /// short, and hangs straight).
    pub drape: f32,
    /// One sheet, not locks; its ends feathered over this share of it.
    pub joined: bool,
    pub feather: f32,
    /// A sheet with so many broad locks in it, side by side, which stand out this far: closed
    /// from every side, and each ends in a round point.
    pub locks: usize,
    pub ridge: f32,
    /// How unlike each other its locks are: where they begin, how high they lie, where they go.
    pub loose: f32,
    /// They end where the hair's own edge is, all the way round.
    pub lies: bool,
}

impl Group {
    /// Whether what comes down there (degrees) goes behind the shoulders. A sheet goes all one way.
    fn goes_behind(&self, az: f32) -> bool {
        let a = if self.joined && self.drape > 0.0 { (self.from + self.to) * 0.5 } else { az };
        ((a + 180.0).rem_euclid(360.0) - 180.0).abs() > BEHIND
    }
}

impl Default for Style {
    fn default() -> Style {
        Style { part: None, across: 1.0, forward: 0.0, back: 0.2, top: 0.15, sides: 0.06, quiff: 0.0, lean: 0.0, fringe: 0.0, high: 0.0, fade: 5.0, taper: 10.0, nape: 14.0, stripes: 1.0, cap: (32, 9), solid: false, crisp: 0.0, real: 0.0, groom: None, groups: vec![] }
    }
}

impl Default for Group {
    fn default() -> Group {
        Group { n: 10, from: -60.0, to: 60.0, along: 8, over: 2, crown: 0.0, start: 0.0, low: None, level: 1.0, top: 0.18, side: 0.12, wide: 1.25, thick: 0.25, point: 0.3, uneven: 0.05, gather: 0.0, toward: 180.0, face: 1.0, vee: 0.0, hem: 0.0, tuck: 0.0, rest: 0.0, hug: 0.0, tuft: 0.0, spread: 90.0, raise: 0.1, flick: 0.0, wave: 0.0, length: 1.4, drape: 0.0, joined: false, feather: 0.12, locks: 0, ridge: 0.0, loose: 0.0, lies: false }
    }
}

/// What it is worn by, and what it is called.
pub(crate) const SWEPT: &str = "base_swept";
pub(crate) const KINDS: [(&str, &str); 5] = [("base_swept", "Swept locks"), ("base_crop", "Crop"), ("base_side_part", "Side part"), ("base_bob", "Bob"), ("base_waves", "Waves")];

pub(crate) fn is_grown(id: &str) -> bool {
    KINDS.iter().any(|k| k.0 == id)
}

/// Its sliders ("Hair shape"): 0, and it is as its [`Style`] was made.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Asked {
    /// Shorter (-1) to longer (1).
    length: f32,
    /// Where it is parted, or without a parting, which way the front is combed: to their right
    /// (-1) or left (1).
    part: f32,
    volume: f32,
    /// How far it comes down over the forehead: to the brows.
    fringe: f32,
    /// How high the front stands.
    lift: f32,
    /// How high up the sides and the back are cut close.
    fade: f32,
    wave: f32,
    /// Ends in (-1) or out (1).
    ends: f32,
    uneven: f32,
    /// How far short hair is in pointed tufts, and how short (-1) or long (1) it is at the sides.
    tufts: f32,
    sides: f32,
    /// Fewer and broader locks (-1) to more (1).
    locks: f32,
    /// How light and dark the strands are, more or less than usual.
    strands: f32,
    /// How far it is drawn as a few big shapes.
    big: f32,
    /// How far it is drawn strand by strand.
    real: f32,
    /// How far single strands are drawn as strokes, and the ink round those.
    drawn: f32,
    inked: f32,
    shave: f32,
    over_face: f32,
    fall: f32,
    bangs: f32,
    /// How far it gathers into solid locks.
    bind: f32,
    /// And how far those are twisted.
    twist: f32,
    /// Where locks that are laid by hand lie.
    swept: crate::hairdo::Shape,
    /// And what the sliders for every cut do to them.
    touch: crate::locks::Touch,
    /// How far stubble is dotted, and how dark it is.
    pub dots: [f32; 2],
    /// How far its hairs are of different colours then.
    tones: f32,
    /// How much of long hair comes before the shoulders then.
    before: f32,
    /// How much gel is all over it, and how it was styled by hand.
    gel: f32,
    spikes: f32,
    spike_size: f32,
    combed: crate::comb::Combed,
    /// How many hairs lie loose.
    strays: f32,
    fine: f32,
    /// How far a painted one is made that finely, and lit in a few tones.
    toned: f32,
    curl: f32,
    coarse: f32,
    /// How far it stands out all round, cut to one round shape.
    ball: f32,
    wild: f32,
    /// What grows on the face and the body then.
    beard: Option<crate::beard::Beard>,
}

/// From how tight a curl on a cartoon's hair is in puffs.
const PUFFS: f32 = 0.4;

impl Asked {
    /// Only what grows on the head.
    pub(crate) fn no_beard(self) -> Asked {
        Asked { beard: None, ..self }
    }

    pub fn of(s: &crate::Settings) -> Asked {
        let painted = s.of("painted").max(s.of("ink"));
        let toned = if painted > 0.0 && s.of("cut_real") > 0.0 && s.of("toon_hair") == 0.0 { s.of("cut_toned") } else { 0.0 };
        // What makes any hair shorter does this too, by growing it shorter instead of cutting it.
        Asked { length: (s.of("cut_length") + s.of("hair_length")).max(-1.0), part: s.of("cut_part"), volume: s.of("cut_volume"), fringe: s.of("cut_fringe"), lift: s.of("cut_lift"), fade: s.of("cut_fade"), wave: if s.of("cut_real") > 0.0 { s.of("cut_wave") } else { s.of("cut_wave").max(s.of("cut_curl")) }, curl: s.of("cut_curl"), coarse: s.of("cut_coarse"), ball: s.of("cut_round"), wild: s.of("cut_frizz"), ends: s.of("cut_ends"), uneven: s.of("cut_uneven"), tufts: s.of("cut_tufts"), sides: s.of("cut_sides"), locks: s.of("cut_locks"), strands: s.of("cut_strands") + s.of("hair_strands"), big: s.of("toon_hair"), real: if s.of("toon_hair") > 0.0 {
            // A cartoon's curls are puffs; its other hair is in big shapes.
            f32::from(s.of("cut_curl") > PUFFS)
        } else { s.of("cut_real") }, drawn: if toned > 0.0 { 0.0 } else { (0.9 * s.of("painted")).max(s.of("ink")) }, inked: if toned > 0.0 { 0.0 } else { s.of("ink").min(s.of("hair_ink") * 1.3) }, tones: s.of("cut_tones"), before: s.of("cut_before"), shave: s.of("cut_shave"), over_face: s.of("cut_sweep"), fall: s.of("cut_across"), bangs: s.of("cut_bangs"), bind: s.of("cut_bind"), twist: s.of("cut_twist"), swept: crate::hairdo::Shape::of(s), touch: crate::locks::Touch::of(s), dots: if s.of("cut_shave") != 0.0 { [s.of("stubble_dots"), s.of("stubble")] } else { [0.0; 2] }, gel: s.of("cut_gel"), spikes: s.of("cut_spikes"), spike_size: s.of("cut_spike_size"), combed: s.combed(), strays: s.of("cut_strays") * if toned > 0.0 { 1.0 } else { 1.0 - painted }, fine: if painted > 0.0 && toned == 0.0 { 0.0 } else { s.of("cut_detail") }, toned, beard: if s.of("cut_real") > 0.0 && s.of("toon_hair") == 0.0 { crate::beard::Beard::of(s, [0; 3]) } else { None } }
    }
}

/// The way round the head a streak that is to be `half` as wide to each side is, that was asked for
/// at `az`. Hair that hangs over broad locks has it on the middle of one, which nothing lies over,
/// and none where the forehead is bare.
pub(crate) fn streak(s: &Style, az: f32, half: f32) -> f32 {
    let Some(g) = s.groups.iter().find(|g| g.low.is_none() && !g.joined) else { return az };
    let span = (g.to - g.from) / (g.n.max(2) - 1) as f32;
    if s.fringe > 0.0 && az.abs() < 40.0 || half > span {
        return az;
    }
    // The ones beside the face are half under the next.
    (1..g.n - 1).map(|i| (g.from + i as f32 * span + 180.0).rem_euclid(360.0) - 180.0).filter(|x| x.signum() == az.signum()).min_by(|a, b| (a - az).abs().total_cmp(&(b - az).abs())).unwrap_or(az)
}

/// `usual` at 0, `less` at -1 and `more` at 1.
fn between(by: f32, less: f32, usual: f32, more: f32) -> f32 {
    usual + (if by < 0.0 { usual - less } else { more - usual }) * by
}

impl Style {
    /// Whether what hangs is one sheet with its locks in it.
    pub fn is_sheet(&self) -> bool {
        self.groups.iter().any(|g| g.locks > 0)
    }

    /// Whether it hangs over the shoulders, and has bones of its own ([`crate::swing`]).
    pub fn is_long(&self) -> bool {
        self.groups.iter().any(|g| g.drape > 0.0)
    }

    /// Whether it has bones: long hair, and what is of single strands from about the jaw on.
    pub fn swings(&self) -> bool {
        self.is_long() || self.groom.is_some_and(|c| !c.puffs && c.level.is_some_and(|l| l > 0.6))
    }

    /// One of [`KINDS`] as it was made.
    fn usual(id: &str) -> Style {
        let (g, s) = (Group::default(), Style::default());
        match id {
            "base_crop" => Style { across: 0.2, forward: 1.0, back: 0.35, top: 0.15, sides: 0.05, quiff: 0.03, taper: 12.0, nape: 26.0, cap: (30, 8), groups: vec![
                Group { joined: true, n: 15, from: -64.0, to: 64.0, along: 7, crown: 1.0, start: 0.3, low: Some(20.0), top: 0.03, side: 0.05, uneven: 0.06, flick: 0.05, feather: 0.25, ..g },
                Group { n: 76, tuft: 0.55, low: Some(42.0), spread: 130.0, raise: 0.1, along: 5, over: 2, wide: 1.0, thick: 0.45, point: 0.7, ..g },
            ], ..s },
            "base_side_part" => Style { part: Some(0.38), forward: 0.3, back: 0.7, top: 0.13, sides: 0.05, quiff: 0.08, taper: 12.0, nape: 26.0, cap: (36, 10), groups: vec![
                Group { joined: true, n: 19, from: -128.0, to: -20.0, along: 11, low: Some(6.0), top: 0.13, side: 0.06, uneven: 0.05, feather: 0.22, ..g },
                Group { n: 6, from: -92.0, to: -28.0, along: 10, over: 3, low: Some(9.0), top: 0.14, side: 0.065, wide: 1.0, thick: 0.22, point: 0.3, uneven: 0.12, flick: 0.03, ..g },
                Group { n: 6, from: 132.0, to: 250.0, along: 8, crown: 1.0, start: 0.02, low: Some(2.0), top: 0.1, side: 0.055, wide: 0.75, thick: 0.4, point: 0.5, uneven: 0.45, flick: 0.07, ..g },
            ], ..s },
            "base_waves" => {
                let (wave, length) = (0.13, 2.1);
                let under = Group { joined: true, along: 15, drape: 0.16, top: 0.12, side: 0.2, wave, length, feather: 0.1, uneven: 0.0, hem: 0.04, ..g };
                let lock = Group { along: 22, drape: 0.34, top: 0.17, side: 0.28, wide: 1.35, thick: 0.6, point: 0.5, uneven: 0.13, flick: 0.6, wave: wave * 1.8, length, ..g };
                // Beside the face and in front of the shoulders, and behind them; locks over it all.
                Style { part: Some(0.3), forward: 0.1, back: 0.1, top: 0.17, sides: 0.1, taper: 6.0, cap: (26, 7), solid: true, groups: vec![
                    Group { n: 6, from: 46.0, to: 95.0, level: 2.75, hug: 1.0, face: 0.25, ..under.clone() },
                    Group { n: 6, from: 265.0, to: 314.0, level: 2.75, hug: 1.0, face: 0.25, ..under.clone() },
                    Group { n: 13, from: 97.0, to: 263.0, level: 3.35, vee: 0.1, ..under },
                    Group { n: 10, from: 99.0, to: 261.0, level: 3.9, vee: 0.12, ..lock.clone() },
                    Group { n: 5, from: 50.0, to: 95.0, level: 3.2, hug: 0.85, face: 0.35, ..lock.clone() },
                    Group { n: 5, from: 265.0, to: 310.0, level: 3.2, hug: 0.85, face: 0.35, ..lock },
                ], ..s }
            }
            _ => Style { part: Some(0.3), forward: 0.1, back: 0.1, top: 0.12, sides: 0.08, taper: 6.0, cap: (26, 7), groups: vec![
                Group { joined: true, n: 31, from: 42.0, to: 318.0, along: 13, level: 1.16, top: 0.06, side: 0.18, face: 0.25, uneven: 0.0, hem: 0.05, tuck: 5.0, hug: 1.0, flick: -0.14, feather: 0.06, ..g },
                Group { n: 13, from: 52.0, to: 312.0, along: 13, level: 1.17, top: 0.07, side: 0.195, face: 0.35, hug: 0.9, wide: 0.85, thick: 0.3, point: 0.35, uneven: 0.07, tuck: 8.0, flick: -0.05, ..g },
            ], ..s },
        }
    }

    /// And as its sliders have it.
    pub fn of(id: &str, to: &Asked) -> Style {
        let mut s = Style::usual(id);
        match &mut s.part {
            // Over to the side it is combed from: the other way it is worn mirrored.
            Some(part) if id == "base_side_part" => *part = between(to.part, 0.05, *part, 0.62),
            Some(part) => *part = between(to.part, -0.5, *part, 0.55),
            None => {
                s.lean = to.part;
                s.across += 0.7 * to.part.abs();
            }
        }
        let full = between(to.volume, 0.45, 1.0, 1.9);
        s.top *= full;
        s.sides *= full;
        s.quiff = s.quiff * full + 0.17 * to.lift;
        s.high = to.fade;
        s.taper += 6.0 * to.fade;
        s.nape -= 10.0 * to.fade;
        s.fringe = to.fringe;
        s.stripes = (s.stripes * (1.0 + to.strands)).max(0.0);
        for g in &mut s.groups {
            g.top *= full;
            g.side *= full;
            g.raise *= full;
            let hangs = g.low.is_none();
            if g.tuft > 0.0 {
                g.tuft *= between(to.length, 0.4, 1.0, 1.6);
            } else if let Some(low) = &mut g.low {
                *low = between(to.length, *low + if g.from == -64.0 { 6.0 } else { 16.0 }, *low, *low - if g.from == -64.0 { 8.0 } else { 16.0 });
            } else {
                g.level = if id == "base_waves" { g.level * between(to.length, 0.62, 1.0, 1.3) } else { between(to.length, 0.62, g.level, 1.85) };
                g.along += (to.length.max(0.0) * 5.0) as usize;
            }
            if id == "base_side_part" && g.joined {
                // Hair for the fringe comes from further over.
                g.to += 40.0 * to.fringe;
            }
            g.flick += to.ends * if hangs { 0.4 } else { 0.25 };
            if g.wave == 0.0 {
                g.length = 1.15;
            }
            g.wave += to.wave * if hangs { 0.17 } else if g.tuft > 0.0 { 1.0 } else { 0.09 };
            g.uneven += to.uneven * if g.joined { 0.07 } else if g.drape > 0.0 { 0.12 } else { 0.3 };
            g.hem += to.uneven * 0.09;
            g.feather *= 1.0 + to.uneven;
            if !g.joined {
                let more = between(to.locks, 0.45, 1.0, 1.6);
                g.n = ((g.n as f32 * more).round() as usize).max(4);
                if g.tuft > 0.0 {
                    g.wide /= more.sqrt();
                }
            }
        }
        if matches!(id, "base_bob" | "base_waves") && to.fringe > 0.0 {
            // It has none of its own: between the two sides, from the parting.
            s.groups.push(Group { joined: true, n: 11, from: -41.0, to: 41.0, along: 8, crown: 0.45, start: 0.1, low: Some(24.0), top: 0.07 * full, side: 0.06 * full, uneven: 0.03 + 0.07 * to.uneven, flick: 0.04 + 0.25 * to.ends, feather: 0.14, wave: 0.09 * to.wave, ..Group::default() });
        }
        if to.big > 0.0 {
            // Fewer and broader, fuller, with even ends and hardly a strand on them.
            let k = to.big;
            (s.top, s.sides, s.stripes) = (s.top * (1.0 + 0.45 * k), s.sides * (1.0 + 0.45 * k), s.stripes * (1.0 - 0.9 * k));
            (s.taper, s.nape, s.fade) = (s.taper * (1.0 - 0.6 * k), s.nape * (1.0 - 0.6 * k), s.fade * (1.0 - 0.5 * k));
            s.solid |= k > 0.5;
            s.crisp = k;
            let long = s.is_long();
            if k > 0.5 && s.groups.iter().any(|g| g.joined && g.low.is_none()) {
                // What hangs is one closed mass with its locks in it: loose ones show what is
                // behind them.
                s.groups.retain(|g| g.joined || g.low.is_some());
                let more = between(to.locks, 0.6, 1.0, 1.6);
                for g in s.groups.iter_mut().filter(|g| g.low.is_none()) {
                    if long {
                        // Before and behind the shoulders, one goes some way under the other.
                        if g.goes_behind(g.from) { (g.from, g.to) = (g.from - 11.0, g.to + 11.0) } else if g.from < 180.0 { g.to += 11.0 } else { g.from -= 11.0 }
                        g.along = g.along.max(20);
                    }
                    g.hug *= 0.6;
                    g.locks = (((g.to - g.from) / 25.0 * more).round() as usize).max(2);
                    g.n = g.locks * 4 + 1;
                    g.ridge = 0.24 * k * full.min(1.2);
                }
            }
            for g in &mut s.groups {
                // What hangs has the ears to clear, which a large head has further out.
                (g.top, g.side) = (g.top * (1.0 + 0.45 * k), g.side * (1.0 + if g.low.is_none() { if g.locks > 0 { 1.1 } else { 1.6 } } else { 0.45 } * k));
                g.uneven *= 1.0 - 0.5 * k;
                // Thicker locks, over a chest that may lean, lie further off it.
                g.drape += if g.drape > 0.0 { (if g.locks > 0 { 0.06 } else { 0.38 }) * k } else { 0.0 };
                g.hem *= 1.0 - 0.7 * k;
                g.feather *= if g.locks > 0 { 0.0 } else { 1.0 - 0.75 * k };
                if !g.joined {
                    let few = 1.0 - 0.55 * k;
                    g.n = ((g.n as f32 * few).round() as usize).max(3);
                    g.thick *= 1.0 + 0.6 * k;
                    if g.tuft > 0.0 {
                        g.wide *= 1.0 + 1.1 * k;
                        g.tuft *= 1.0 + 0.15 * k;
                        g.spread *= 1.0 - 0.45 * k;
                        g.raise *= 1.0 + 0.25 * k;
                    }
                }
            }
        }
        if to.real > 0.0 || id == SWEPT {
            s.stranded(to.real.max(f32::from(id == SWEPT)));
            s.groom = Some(cut(id, to, &s));
        }
        s
    }

    /// Lay narrow strips of strands over what it is, in place of its broad locks.
    fn stranded(&mut self, much: f32) {
        self.real = much;
        let was = std::mem::take(&mut self.groups);
        if was.iter().all(|g| g.low.is_some()) {
            // Its sides and back, which are only the cap otherwise: what goes down from the parting,
            // and from the crown.
            let g = Group { over: 1, thick: 0.0, point: 0.0, loose: 1.0, lies: true, low: Some(0.0), along: 13, top: 0.1, side: 0.065, wide: 3.0, flick: 0.02, ..Group::default() };
            self.groups.push(Group { n: (62.0 * much) as usize + 3, from: if was.iter().any(|g| g.tuft > 0.0) { 52.0 } else { 14.0 }, to: 125.0, crown: if was.iter().any(|g| g.tuft > 0.0) { 0.7 } else { 0.0 }, ..g.clone() });
            self.groups.push(Group { n: (30.0 * much) as usize + 3, from: 232.0, to: 304.0, crown: if was.iter().any(|g| g.tuft > 0.0) { 0.7 } else { 0.0 }, ..g.clone() });
            self.groups.push(Group { n: (130.0 * much) as usize + 3, from: 92.0, to: 268.0, crown: 1.0, start: 0.02, ..g });
        }
        for g in was {
            let thin = Group { over: 1, thick: 0.0, point: 0.0, joined: false, loose: 1.0, ..g.clone() };
            if g.tuft > 0.0 {
                self.groups.push(Group { n: (g.n as f32 * 3.6 * much) as usize + 4, wide: 1.15, tuft: g.tuft * 1.05, along: 6, ..thin });
                continue;
            }
            let span = (g.to - g.from).abs();
            let along = if g.drape > 0.0 { 30 } else { (g.along + 3).clamp(12, 18) };
            // Broad locks waved further than what is under them.
            let (wave, flick) = if g.drape > 0.0 && !g.joined { (g.wave * 0.62, g.flick * 0.5) } else { (g.wave, g.flick) };
            // As many as lie over each other three deep.
            let n = ((span / if g.joined { 2.3 } else { 3.0 }) * much) as usize + 3;
            let strips = Group { n, along, wave, flick, wide: 3.4 * (n as f32 / span * 2.0).max(1.0), uneven: g.uneven + if g.low.is_some() { 0.22 } else { 0.07 }, top: g.top + 0.02, side: g.side + 0.01 + if g.drape > 0.0 && !g.joined { -0.07 } else { 0.0 }, ..thin };
            if g.joined {
                self.groups.push(Group { feather: 0.4, top: g.top - 0.05, side: g.side * 0.7 - 0.02, ..g });
            }
            self.groups.push(strips);
        }
    }
}

/// The same as it is grown hair by hair.
fn cut(id: &str, to: &Asked, s: &Style) -> crate::groom::Cut {
    let full = between(to.volume, 0.45, 1.0, 1.9);
    let long = between(to.length, 0.45, 1.0, 1.7);
    let strips = between(to.locks, 0.6, 1.0, 1.5) * (0.5 + 0.5 * to.real);
    let base = crate::groom::Cut { part: s.part, across: 0.0, forward: 0.0, swirl: 0.9, top: 0.5, front: 0.5, sides: 0.2, nape: 0.14, level: None, before: to.before, vee: 0.0, layers: 0.0, lift: 34.0 * full.sqrt() + 14.0 * to.lift, flat: 14.0, body: full, loft: [0.36 * to.volume.max(0.0), 0.12 * to.lift.max(0.0)], hold: 0.75, wave: 0.09 * to.wave.max(0.0), length: 1.15, uneven: 0.16 + 0.3 * to.uneven.max(0.0), frizz: 0.12, tones: to.tones, high: to.fade, taper: 0.0, choppy: 0.0, tufts: to.tufts, near_ears: to.sides, quiff: 0.0, ball: 0.0, gel: to.gel, spikes: to.spikes, spike: between(to.spike_size, 0.65, 1.0, 1.6), combed: to.combed, curl: 0.0, coarse: 0.0, wild: 0.0, drawn: to.drawn, inked: to.inked, puffs: to.big > 0.0, shave: to.shave, over_face: to.over_face, fall: to.fall, bangs: [to.bangs, 0.3 * to.fringe], bind: to.bind, twist: to.twist, laid: None, ends: to.ends, edge: 6.0, strips: 200, wide: 1.0, along: 7, strays: to.strays, fine: to.fine, toned: to.toned, beard: to.beard };
    let mut c = match id {
        "base_crop" => crate::groom::Cut { part: None, across: 0.5 * to.part, forward: 0.55, lift: 46.0 * full.sqrt() + 14.0 * to.lift, top: 0.62 * long, front: (0.52 + 0.3 * to.fringe) * long, sides: 0.24 * long, nape: 0.16 * long, uneven: 0.35 + 0.3 * to.uneven, strips: 170, wide: 0.75, taper: 26.0 + 20.0 * to.fade.max(0.0), choppy: 0.75 + 0.25 * to.locks.clamp(-1.0, 1.0), along: 5, ..base },
        "base_side_part" => crate::groom::Cut { across: 0.6, forward: -0.35 + 0.8 * to.fringe, top: 1.0 * long, front: 1.3 * long, sides: 0.42 * long, nape: 0.2 * long, body: 0.45 * full, lift: 16.0 * full + 24.0 * to.lift, strips: 130, wide: 0.8, taper: 24.0 + 20.0 * to.fade.max(0.0), choppy: 0.12, quiff: 0.55 + 0.45 * to.lift.clamp(-1.0, 1.0), along: 9, ..base },
        SWEPT => crate::groom::Cut { level: Some(1.2), laid: Some((to.swept, to.touch)), puffs: false, shave: -0.6, bind: 1.0, loft: [0.0; 2], across: 0.25, forward: -0.5, lift: 8.0, body: 0.5, strips: 150, wide: 1.1, along: 16, ..base },
        "base_waves" => crate::groom::Cut { level: Some(between(to.length, 1.7, 2.9, 3.9)), vee: 0.45, layers: 0.9, across: 0.25, forward: -0.5, lift: 14.0 * full, body: 0.6 * full, wave: if to.wave < 0.0 { 0.23 * (1.0 + 0.93 * to.wave) } else { 0.23 + 0.15 * to.wave }, length: 1.25, frizz: 0.25, uneven: 0.3 + 0.4 * to.uneven, strips: 64, wide: 1.25, along: 24, ..base },
        _ => crate::groom::Cut { level: Some(between(to.length, 0.7, 1.2, 1.9)), across: 0.25, forward: -0.5, lift: 13.0 * full + 26.0 * to.lift.max(0.0), quiff: 0.5 * to.lift.max(0.0), wave: 0.2 * to.wave.max(0.0), length: 1.05, layers: 0.6 * to.uneven.max(0.0), body: 0.6 * full, uneven: 0.07 + 0.3 * to.uneven.max(0.0), frizz: 0.1, strips: 150, wide: 1.1, along: 16, ..base },
    };
    c.strips = (c.strips as f32 * strips) as usize;
    if c.level.is_none() && to.sides != 0.0 {
        let much = between(to.sides, 0.35, 1.0, 2.4);
        c.sides *= much;
        c.nape *= much.sqrt();
        c.taper *= between(to.sides, 1.5, 1.0, 0.1);
    }
    if c.level.is_none() && to.ball > 0.0 {
        c.ball = to.ball;
        // As thick all round as it is long on top: a few centimetres to a hand's breadth.
        c.top += (between(to.length, 0.22, 0.62, 1.3) * between(to.volume, 0.7, 1.0, 1.25) - c.top) * to.ball;
        // Its edge is as it grows, but where it is faded.
        c.taper += (46.0 * to.fade.max(0.0) - c.taper) * to.ball;
    }
    // A few broad strips don't cover the forehead: a fringe across it takes some finer ones.
    if c.fall.max(c.bangs[0]) > 0.0 && c.level.is_some() && to.drawn == 0.0 {
        c.fine = c.fine.max(0.35 * smooth(0.0, 0.3, c.fall.max(c.bangs[0])));
    }
    // Solid locks are made their own way, and puffs are.
    if c.toned > 0.0 {
        c.fine = c.fine.max(0.2);
    }
    // Locks laid by hand are combed loose, but for a cartoon's smooth ones. (Painted, they are lit by
    // the lock.)
    c.fine = if c.laid.as_ref().is_some_and(|l| c.toned > 0.0 || !l.1.smooth) { c.fine } else if to.bind >= 1.0 || c.laid.is_some() || c.puffs { 0.0 } else { c.fine * (1.0 - to.bind) };
    c.of_kind(to.curl, to.coarse, to.wild)
}

/// How low hair grows, each way round the head, in degrees up from the skull's middle.
const LINE: [(f32, f32); 12] = [(0.0, 27.0), (22.0, 28.0), (40.0, 25.0), (52.0, 12.0), (60.0, -4.0), (68.0, -28.0), (80.0, -32.0), (90.0, -16.0), (102.0, -10.0), (118.0, -24.0), (140.0, -44.0), (181.0, -47.0)];

/// And where they are cut close: level round the sides and behind.
const FADED: [(f32, f32); 4] = [(0.0, 27.0), (55.0, 20.0), (105.0, 17.0), (181.0, -8.0)];

fn on(line: &[(f32, f32)], az: f32) -> f32 {
    let a = az.abs();
    let i = line.iter().position(|l| l.0 > a).unwrap_or(line.len() - 1).max(1);
    let (p, q) = (line[i - 1], line[i]);
    p.1 + (q.1 - p.1) * smooth(p.0, q.0, a)
}

pub(crate) fn first(az: f32) -> f32 {
    on(&LINE, az)
}

fn grows(s: &Style, az: f32) -> f32 {
    let low = on(&LINE, az);
    low + (on(&FADED, az) - low).max(0.0) * s.high * smooth(42.0, 58.0, az.abs())
}

/// How much hair there is at a place on the scalp: none at the edge to all of it a little further in.
fn there(s: &Style, p: Vec3) -> f32 {
    let (az, el) = round(p);
    let soft = s.fade + (s.taper - s.fade) * smooth(50.0, 75.0, az.abs()) + (s.nape - s.taper) * smooth(100.0, 135.0, az.abs());
    (el - grows(s, az)) / soft
}

/// How dark the scalp is there.
pub(crate) fn covered(s: &Style, p: Vec3) -> f32 {
    let (az, el) = round(p);
    if let Some(cut) = &s.groom {
        // Cut to nothing it is stubble.
        let low = el - on(&LINE, az);
        let close = if cut.taper > 0.0 { 0.62 * smooth(0.0, 0.5 * cut.taper, low) * smooth(80.0, 110.0, az.abs()) } else { 0.0 };
        // As it is where one side is shaved.
        let close = close.max(if cut.shave != 0.0 { 0.66 * smooth(-1.0, 3.0, low) * f32::from(cut.starts(az) > on(&LINE, az) + 1.0) } else { 0.0 });
        // The hair has its own roots: only a shade between them, well inside its edge.
        let room = if cut.level.is_none() { cut.ear_room() } else { 1.0 };
        return (0.45 * smooth(6.0, 16.0, el - cut.starts(az)) * smooth(1.0, 1.5, ((Vec3::new(p.x.abs(), p.y, p.z) - Vec3::new(0.86, 7.2, 0.36)) / Vec3::new(0.24, 0.4, 0.32)).length() * room)).max(close);
    }
    // Cut close it is stubble, less and less of it down to where hair grows at all.
    let (first, now) = (on(&LINE, az), grows(s, az));
    let stubble = if now > first + 0.5 { 0.62 * smooth(first - 1.0, now + 4.0, el) } else { 0.0 };
    smooth(-0.15 + 0.95 * s.crisp, 1.1 - 0.05 * s.crisp, there(s, p)).max(stubble)
}

pub(crate) fn on_skull(az: f32, el: f32) -> Vec3 {
    let (a, e) = (az.to_radians(), el.to_radians());
    let way = Vec3::new(a.sin() * e.cos(), e.sin(), a.cos() * e.cos());
    let mut p = MIDDLE + way;
    for _ in 0..6 {
        p -= way * Skull::get().off(p);
    }
    p
}

pub(crate) fn body() -> &'static Under {
    static BODY: OnceLock<Under> = OnceLock::new();
    BODY.get_or_init(|| {
        let b = Body::get();
        let skin = &b.parts[0];
        let mut n = vec![Vec3::ZERO; b.base.len()];
        let tris: Vec<[usize; 3]> = b.indices[skin.start..skin.start + skin.len].as_chunks::<3>().0.iter().map(|t| t.map(|i| b.verts[i as usize] as usize)).collect();
        for t in &tris {
            let x = (b.base[t[1]] - b.base[t[0]]).cross(b.base[t[2]] - b.base[t[0]]);
            t.iter().for_each(|v| n[*v] += x);
        }
        let mut u = Under::default();
        u.add(tris.iter().filter(|t| t.iter().all(|v| b.base[*v].y > 1.5 && b.base[*v].x.abs() < 2.2)).map(|t| (t.map(|v| b.base[v] * 0.1), t.map(|v| n[v].normalize_or_zero()))));
        u
    })
}

pub(crate) fn out(p: Vec3) -> Vec3 {
    (p - Skull::from(p)).normalize_or(Vec3::Y)
}

fn way(az: f32, el: f32) -> Vec3 {
    let (a, e) = (az.to_radians(), el.to_radians());
    Vec3::new(a.sin() * e.cos(), e.sin(), a.cos() * e.cos())
}

/// Where the hair goes round from, behind.
const CROWN: (f32, f32) = (180.0, 66.0);

fn combed(s: &Style, p: Vec3) -> Vec3 {
    let d = p - MIDDLE;
    let el = round(p).1;
    let part = s.part.unwrap_or(0.0);
    let side = if s.part.is_some() { if d.x >= part { 1.0 } else { -1.0 } } else { (d.x * 3.0 * (1.0 - s.lean.abs()) + s.lean).clamp(-1.0, 1.0) };
    let front = smooth(-0.55, -0.05, d.z);
    let top = Vec3::new(side * s.across, 0.0, s.forward);
    let c = way(CROWN.0, CROWN.1);
    let behind = Vec3::new(d.x - c.x, 0.0, d.z - c.z).normalize_or(Vec3::NEG_Z) + Vec3::NEG_Y * 0.4;
    let on_top = behind.lerp(top, front);
    let down = Vec3::new(0.0, -1.0, -s.back * smooth(150.0, 80.0, round(p).0.abs()));
    let to = on_top.lerp(down, smooth(48.0, 14.0, el));
    let o = out(p);
    (to - o * to.dot(o)).normalize_or(Vec3::NEG_Y)
}

/// How far the cap stands off the skull there.
fn cap_off(s: &Style, az: f32, el: f32) -> f32 {
    let d = way(az, el);
    let mut off = s.sides + (s.top - s.sides) * smooth(0.0, 88.0, el);
    off += s.quiff * smooth(70.0, 20.0, az.abs()) * smooth(80.0, 55.0, el);
    if let Some(p) = s.part {
        // It is lowest along the parting.
        off *= 1.0 - 0.75 * (-((d.x - p) / 0.13).powi(2)).exp() * smooth(-0.4, 0.0, d.z) * smooth(20.0, 40.0, el);
    }
    0.012 + off * smooth(0.0, 26.0, el - grows(s, az))
}

const FINE: usize = 48;
/// How far down the forehead (degrees) a whole fringe goes.
const FRINGE: f32 = 22.0;

/// The middle line of one of many tufts: from its place on the cap a little way over it.
fn tuft(s: &Style, g: &Group, k: usize, i: usize) -> Vec<Vec3> {
    let rand = |n: u32| hash(k as u32 * 23 + n, 733);
    let az = (i as f32 * 137.507_77 + 14.0 * (rand(1) - 0.5)).rem_euclid(360.0) - 180.0;
    // Even over the head above that height, which is lower behind.
    let low = g.low.unwrap_or(40.0) + 6.0 * smooth(105.0, 150.0, az.abs());
    let (low, high) = (low.max(grows(s, az) + 6.0).to_radians().sin(), 0.995);
    let el = (high + (low - high) * (i as f32 + 0.5) / g.n as f32).asin().to_degrees();
    let mut d = way(az, el);
    let up = 0.4 + 0.6 * smooth(20.0, 58.0, el);
    let front = smooth(58.0, 30.0, az.abs()) * smooth(64.0, 50.0, el);
    // Those beside each other lean much the same way, so they lie in clumps.
    let clump = (az * 0.045 + el * 0.09).sin() * 0.6 + (az * 0.021 - el * 0.13 + 2.0).sin() * 0.4;
    let turn = (g.spread * (0.45 * clump + 0.5 * (rand(2) - 0.5)) * (1.0 - 0.6 * front) * up).to_radians();
    let long = g.tuft * (0.55 + 1.1 * rand(3).powf(1.6)) * (1.0 + 0.25 * front * rand(8)) * (1.0 - 0.35 * front * smooth(0.55, 1.0, rand(3))) * (0.6 + 0.4 * up);
    let raise = g.raise * (0.6 + 0.8 * rand(4)) * up * (1.0 - 0.5 * front);
    // Curled round, to one side or the other.
    let curl = g.wave * 3.6 * if rand(5) < 0.5 { 1.0 } else { -1.0 } * (0.6 + 0.4 * rand(6));
    let step = long / FINE as f32;
    let skull = Skull::get();
    let mut at = vec![];
    for j in 0..=FINE {
        let u = j as f32 / FINE as f32;
        let (az, el) = round(MIDDLE + d);
        let off = cap_off(s, az, el) - 0.015 + raise * (smooth(0.0, 0.65, u) - 0.45 * smooth(0.55, 1.0, u)) + 0.03 * front * u + g.flick * 0.35 * up * u * u;
        let mut p = MIDDLE + d;
        for _ in 0..4 {
            p += d * (off - skull.off(p));
        }
        at.push(p);
        let way = wundur_render::glam::Quat::from_axis_angle(d, turn * (0.6 + 0.6 * u) + curl * u) * combed(s, p);
        d = (d + way * step / (p - MIDDLE).length()).normalize();
    }
    (0..g.along).map(|i| at[i * FINE / (g.along - 1)]).collect()
}

/// Round the head from here back (degrees) long hair goes behind the shoulders.
pub(crate) const BEHIND: f32 = 96.0;

/// How far forward and how far back the body reaches, over tenths of its width and height.
fn reaches(p: Vec2, behind: bool) -> f32 {
    const WIDE: usize = 45;
    const HIGH: usize = 60;
    static AT: OnceLock<[Vec<f32>; 2]> = OnceLock::new();
    let all = AT.get_or_init(|| [1.0f32, -1.0].map(|way| {
        let b = Body::get();
        let skin = &b.parts[0];
        let mut z = vec![f32::MIN; WIDE * HIGH];
        for t in b.indices[skin.start..skin.start + skin.len].as_chunks::<3>().0 {
            let t = t.map(|i| b.base[b.verts[i as usize] as usize]);
            let q = t.map(|p| Vec2::new((p.x + 2.2) * 10.0, (MIDDLE.y - p.y) * 10.0));
            let area = (q[1] - q[0]).perp_dot(q[2] - q[0]);
            let (lo, hi) = (q[0].min(q[1]).min(q[2]).ceil().max(Vec2::ZERO), q[0].max(q[1]).max(q[2]).floor());
            for y in lo.y as usize..=(hi.y.max(-1.0) + 1.0) as usize {
                for x in lo.x as usize..=(hi.x.max(-1.0) + 1.0) as usize {
                    let c = Vec2::new(x as f32, y as f32);
                    let k = [0, 1, 2].map(|k| (q[(k + 1) % 3] - c).perp_dot(q[(k + 2) % 3] - c) / area);
                    if x < WIDE && y < HIGH && k.iter().all(|v| *v >= -0.01) {
                        let o = &mut z[y * WIDE + x];
                        *o = o.max((0..3).map(|i| t[i].z * k[i]).sum::<f32>() * way);
                    }
                }
            }
        }
        // Over the shoulders, and past them, it is as it is lower down.
        for y in (0..HIGH - 1).rev() {
            (0..WIDE).for_each(|x| if z[y * WIDE + x] == f32::MIN { z[y * WIDE + x] = z[(y + 1) * WIDE + x] });
        }
        for _ in 0..3 {
            let was = z.clone();
            for (y, x) in (1..HIGH - 1).flat_map(|y| (1..WIDE - 1).map(move |x| (y, x))) {
                let near = [was[y * WIDE + x - 1], was[y * WIDE + x + 1], was[(y - 1) * WIDE + x], was[(y + 1) * WIDE + x]];
                z[y * WIDE + x] = was[y * WIDE + x].max(near.iter().sum::<f32>() / 4.0);
            }
        }
        z
    }));
    let q = Vec2::new((p.x + 2.2) * 10.0, (MIDDLE.y - p.y) * 10.0).clamp(Vec2::ZERO, Vec2::new(WIDE as f32 - 1.01, HIGH as f32 - 1.01));
    let (i, f) = (q.y as usize * WIDE + q.x as usize, q.fract());
    let z = &all[behind as usize];
    let l = |a: f32, b: f32, t: f32| a + (b - a) * t;
    l(l(z[i], z[i + 1], f.x), l(z[i + WIDE], z[i + WIDE + 1], f.x), f.y) * if behind { -1.0 } else { 1.0 }
}

/// Where long hair hangs from `from`, beside the head: down it, and before or behind the shoulder.
fn draped(g: &Group, az: f32, from: Vec3, level: f32, beside: f32, odd: [f32; 3]) -> Vec<Vec3> {
    let (side, a) = (if az < 0.0 { -1.0 } else { 1.0 }, az.abs());
    let behind = g.goes_behind(az);
    // How far to the side it comes down on the body.
    let to = if behind { 1.5 * ((180.0 - a) / (180.0 - BEHIND)).min(1.0).powf(0.9) - 0.12 * smooth(BEHIND, BEHIND - 11.0, a) } else { 0.75 + 0.6 * smooth(46.0, BEHIND, a) - 0.1 * smooth(BEHIND, BEHIND + 11.0, a) };
    let long = (from.y - level).max(0.1);
    let skull = Skull::get();
    (1..=(long / 0.05) as usize).map(|i| {
        let y = from.y - i as f32 * 0.05;
        let (down, t) = (MIDDLE.y - y, i as f32 * 0.05 / long);
        let mut p = Vec3::new(from.x, y, from.z);
        if behind {
            // In a little under the back of the head.
            p.z += 0.25 * smooth(0.3, 1.2, down) * smooth(110.0, 170.0, a);
        }
        let hug = g.hug * smooth(104.0, 72.0, a) * smooth(-0.15, 0.6, down) * smooth(1.6, 0.9, down);
        p -= out(p) * (skull.off(p) - beside * 0.5 - 0.03).max(0.0) * hug;
        let x = to * side;
        let z = reaches(Vec2::new(x, y), behind) + if behind { -1.0 } else { 0.6 } * (g.drape + 0.16 * odd[0]);
        let k = smooth(0.75, 1.75, down);
        p = p.lerp(Vec3::new(x, y, if behind { z.min(p.z + 0.4) } else { z }), k);
        // Its end curls out, and to one side.
        let end = smooth(0.55, 1.0, t) * smooth(0.6, 2.6, long) * if behind { 1.0 } else { 0.7 };
        let away = Vec3::new(p.x * 0.5, 0.0, if behind { -1.0 } else { 0.4 }).normalize();
        p += (away * (0.35 + 0.65 * odd[1]) + Vec3::X * (odd[2] * 2.0 - 1.0) * 0.45) * g.flick * end * end * 0.75;
        p.y += g.flick * 0.3 * end * end * end * odd[1];
        p
    }).collect()
}

/// Which of a sheet's own locks comes down there, and where across it (-1 to 1).
fn within(g: &Group, az: f32) -> Option<(usize, f32)> {
    (g.locks > 0).then(|| {
        let x = (az - g.from) / (g.to - g.from) * g.locks as f32;
        let i = (x.max(0.0) as usize).min(g.locks - 1);
        (i, ((x - i as f32) * 2.0 - 1.0).clamp(-1.0, 1.0))
    })
}

/// A lock's middle line: from the parting or the crown over the head, then hanging.
fn line(s: &Style, g: &Group, az: f32, k: usize) -> Vec<Vec3> {
    let lock = within(g, az);
    let behind = g.goes_behind(az);
    let az = (az + 180.0).rem_euclid(360.0) - 180.0;
    let rand = |n: u32| hash(k as u32 * 17 + n, 991);
    let az = az + g.loose * ((rand(13) - 0.5) * 6.0 + (hash(k as u32 / 5, 313) - 0.5) * 11.0);
    let az = if g.loose > 0.0 { let a = (az + 180.0).rem_euclid(360.0) - 180.0; if g.drape > 0.0 { one_way(a, behind) } else { a } } else { az };
    let odd = if g.locks > 0 { 0.0 } else { (rand(1) - 0.5) * 2.0 * g.uneven };
    // Those that come down further back begin further back along the parting.
    let along = smooth(40.0, 140.0, az.abs());
    let x = s.part.unwrap_or(0.0);
    let from_part = {
        let z = 0.72 - 1.05 * along;
        let x = x * (1.0 - smooth(0.5, 1.0, along)) + 0.05 * az.signum() * (1.0 - along);
        Vec3::new(x, (1.0 - x * x - z * z).max(0.05).sqrt(), z)
    };
    let a = from_part.lerp(way(CROWN.0, CROWN.1), g.crown).normalize();
    let low = if g.lies { Some(grows(s, az) + 1.0 + 16.0 * rand(14).powf(1.5)) } else { g.low };
    let low = low.map_or(-2.0, |l| l + odd * 30.0 - s.fringe * FRINGE * smooth(72.0, 40.0, az.abs()));
    let b = way(az, low);
    let skull = Skull::get();
    let on = |d: Vec3, off: f32| {
        let mut p = MIDDLE + d;
        for _ in 0..4 {
            p += d * (off - skull.off(p));
        }
        p
    };
    let beside = g.side * (g.face + (1.0 - g.face) * smooth(38.0, 85.0, az.abs()));
    let arc = a.angle_between(b).max(1e-3);
    let begin = g.start + g.loose * 0.55 * rand(11).powf(1.4) * (1.0 - g.start);
    let lift = 1.0 - g.loose * 0.6 * rand(12);
    let mut at: Vec<Vec3> = (0..=FINE).map(|i| {
        let t = begin + (1.0 - begin) * i as f32 / FINE as f32;
        let d = ((a * ((1.0 - t) * arc).sin() + b * (t * arc).sin()) / arc.sin().max(1e-3)).normalize();
        let el = round(MIDDLE + d).1;
        // Flat where it leaves the scalp, over the cap from there on.
        let own = (beside + (g.top - beside) * smooth(10.0, 55.0, el)) * lift;
        // On the very top it lies on the cap, or one sees through under it from in front.
        let own = own * (1.0 - 0.8 * smooth(52.0, 74.0, el));
        // A sheet's edges lie down on the cap.
        let own = if g.joined && g.low.is_some() { own * smooth(-4.0, 30.0, (az - g.from).min(g.to - az)) } else { own };
        let u = i as f32 / FINE as f32;
        let mut off = cap_off(s, round(MIDDLE + d).0, if g.low.is_some() { el } else { el.max(grows(s, az) + 26.0 * (g.face * 0.6 + 0.4 + (0.6 - g.face * 0.6) * smooth(38.0, 85.0, az.abs()))) }) + (own - 0.02) * smooth(0.0, 0.45, u) + 0.02 * rand(4);
        if g.low.is_some() {
            // Its end lies down on the head again, or stands off it.
            off += (g.flick * 0.35 - own * 0.6) * smooth(0.6, 1.0, u);
        }
        on(d, off.max(0.012))
    }).collect();
    if g.low.is_none() {
        // Each lock ends in a round point, one lower than the next.
        let ends = lock.map_or(0.0, |(i, x)| { let own = hash(i as u32 * 7 + 3, 377); (0.1 + 1.1 * g.uneven) * x * x + (1.0 - x * x) * own * (0.05 + 2.2 * g.uneven) });
        let level = MIDDLE.y - g.level * (1.0 + odd + g.vee * smooth(100.0, 180.0, az.abs()) + g.hem * ((az * 0.07 + 1.0).sin() * 0.5 + (az * 0.173 + 2.3).sin() * 0.35 + (az * 0.31).sin() * 0.25) - ends);
        let mut p = at[FINE];
        if g.drape > 0.0 {
            at.extend(draped(g, az, p, level, beside, [if g.joined { 0.5 } else { (k % 2) as f32 }, if lock.is_some() { 0.5 } else { rand(8) }, if lock.is_some() { 0.5 } else { rand(9) }]));
            p.y = f32::MIN;
        }
        let first = p;
        let step = 0.05;
        let mut pull = 0.0;
        let r0 = Vec3::new(p.x, 0.0, p.z - MIDDLE.z);
        while p.y > level {
            p.y -= step;
            let t = (first.y - p.y) / (first.y - level).max(0.1);
            let turn = ((g.toward - az.abs()) * az.signum() * g.gather * smooth(MIDDLE.y - 0.5, MIDDLE.y - 1.45, p.y) + az.signum() * g.tuck * smooth(95.0, 45.0, az.abs()) * smooth(MIDDLE.y + 0.1, MIDDLE.y - 1.0, p.y)).to_radians();
            let r = Vec3::new(r0.x * turn.cos() + r0.z * turn.sin(), 0.0, r0.z * turn.cos() - r0.x * turn.sin());
            let end = smooth(0.35, 1.0, t);
            let mut q = Vec3::new(0.0, p.y, MIDDLE.z) + r * (1.0 + g.flick * 0.4 * end * end);
            if g.rest > 0.0 {
                // In to the neck, and below it to the back.
                let (o, clear) = (out(q), 0.014 + beside * 0.02);
                let most = (Vec3::new(q.x, 0.0, q.z - MIDDLE.z).length() - 0.3).max(0.0);
                let room = (0..=(most / 0.04) as usize).map(|j| j as f32 * 0.04)
                    .find(|x| body().push_close((q - o * *x) * 0.1, clear, 0.1).is_some());
                pull = room.unwrap_or(pull);
                q -= o * pull * g.rest * smooth(MIDDLE.y - 0.35, MIDDLE.y - 1.2, q.y);
            }
            let hug = g.hug * smooth(104.0, 72.0, az.abs()) * smooth(MIDDLE.y + 0.15, MIDDLE.y - 0.6, q.y);
            q -= out(q) * (skull.off(q) - beside * 0.5 - 0.03).max(0.0) * hug;
            let (off, least) = (skull.off(q), beside * 0.5);
            if q.y > MIDDLE.y - 1.5 && off < least {
                q += out(q) * (least - off);
            }
            if q.y < MIDDLE.y - 0.8 && let Some(d) = body().push_close(q * 0.1, 0.03 + 0.006 * rand(6), 0.08) {
                q += d * 10.0;
            }
            at.push(q);
        }
    }
    let n = at.len() - 1;
    for _ in 0..if g.low.is_none() && g.level > 1.8 { 14 } else { 5 } {
        let was = at.clone();
        (1..n).for_each(|i| at[i] = was[i] * 0.5 + (was[i - 1] + was[i + 1]) * 0.25);
    }
    if g.wave > 0.0 {
        // Long locks each have waves of their own.
        let own = g.drape > 0.0 && !g.joined;
        // Strands beside each other wave together, nearly.
        let rand = |n: u32| if g.loose > 0.0 { hash((k / 9) as u32 * 17 + n, 991) * 0.75 + rand(n) * 0.25 } else { rand(n) };
        let length = g.length * if own { 0.82 + 0.36 * rand(10) } else { 1.0 };
        let was = at.clone();
        for i in 1..=n {
            let along = (was[(i + 1).min(n)] - was[i - 1]).normalize_or(Vec3::NEG_Y);
            let o = out(was[i]);
            let turn = ((MIDDLE.y - was[i].y) / length + 0.16 * (round(was[i]).0.to_radians() * 2.0).sin() + (rand(7) - 0.5) * if own { 0.45 } else if lock.is_some() { 0.0 } else { 0.12 }) * std::f32::consts::TAU;
            let much = g.wave * if g.low.is_some() { smooth(0.15, 0.6, i as f32 / n as f32) } else { smooth(0.6, -0.6, was[i].y - MIDDLE.y) };
            at[i] += along.cross(o).normalize_or_zero() * turn.sin() * much + o * ((turn + 1.3).sin() * 0.45 + 0.45) * much;
        }
    }
    if let Some((_, x)) = lock {
        // They stand out in their middles, and turn in at their ends.
        let was = at.clone();
        for i in 1..=n {
            let t = i as f32 / n as f32;
            // Where two sheets lie over each other, the one behind is outside.
            let under = if g.drape > 0.0 && !g.goes_behind(az) { 0.07 * smooth(BEHIND - 12.0, BEHIND, az.abs()) } else { 0.0 };
            at[i] += out(was[i]) * (-under + g.ridge * (1.0 - x * x).max(0.0).powf(0.7) * smooth(0.0, 0.3, t) - 0.16 * smooth(0.88, 1.0, t));
        }
    }
    let mut far = vec![0.0];
    at.windows(2).for_each(|w| far.push(far.last().unwrap() + w[0].distance(w[1])));
    (0..g.along).map(|i| {
        // Closer together where it hangs, for its waves.
        let x = if g.drape > 0.0 { far[n] * (i as f32 / (g.along - 1) as f32).powf(0.8) } else { far[n] * i as f32 / (g.along - 1) as f32 };
        let k = far.partition_point(|f| *f < x).clamp(1, n);
        at[k - 1].lerp(at[k], (x - far[k - 1]) / (far[k] - far[k - 1]).max(1e-6))
    }).collect()
}

/// `az` held to before the shoulder, or behind it.
fn one_way(az: f32, behind: bool) -> f32 {
    let az = (az + 180.0).rem_euclid(360.0) - 180.0;
    (if behind { az.abs().max(BEHIND + 0.1) } else { az.abs().min(BEHIND - 0.1) }) * az.signum()
}

/// How far each place that hangs stands out of its sheet (tenths of a metre), for sheets with
/// locks in them: what is laid on a body keeps its form there.
pub(crate) fn stands(s: &Style, first: &[Vec3], comes: &[f32]) -> Option<Vec<f32>> {
    if !s.is_sheet() || s.groom.is_some() {
        return None;
    }
    let (cols, rows) = s.cap;
    let mut all = vec![0.0; cols * (rows + 1)];
    for g in &s.groups {
        for i in 0..g.n {
            let x = within(g, g.from + i as f32 * (g.to - g.from) / (g.n.max(2) - 1) as f32).map_or(0.0, |w| g.ridge * (1.0 - w.1 * w.1));
            all.extend(std::iter::repeat_n(x, g.along));
        }
    }
    debug_assert!(all.len() == first.len() && comes.len() == first.len());
    Some(all)
}

fn count(s: &Style) -> usize {
    s.groups.iter().filter(|g| !g.joined).map(|g| g.n).sum()
}

/// From where to where round the head the sheets go, together.
fn sheets(s: &Style) -> (f32, f32) {
    s.groups.iter().filter(|g| g.joined).fold((f32::MAX, f32::MIN), |(a, b), g| (a.min(g.from), b.max(g.to)))
}

/// All of it, and for each of its places, how far round the head the strands there come down (degrees
/// to their left).
pub(crate) fn made(s: &Style) -> (Made, Vec<f32>) {
    if let Some(cut) = &s.groom {
        let all = cut.strips();
        let m = &all.made;
        return (Made { at: m.at.clone(), verts: m.verts.clone(), uv: m.uv.clone(), indices: m.indices.clone() }, all.comes.clone());
    }
    let mut comes = vec![];
    let mut m = Made { at: vec![], verts: vec![], uv: vec![], indices: vec![] };
    // The cap.
    let (cols, rows) = s.cap;
    for r in 0..=rows {
        for c in 0..cols {
            let az = c as f32 / cols as f32 * 360.0 - 180.0;
            let low = grows(s, az) - 1.0;
            let el = low + (90.0 - low) * (r as f32 / rows as f32).powf(0.9);
            let d = way(az, el);
            let mut p = MIDDLE + d;
            for _ in 0..4 {
                // Single strands lie over it, not through it.
                p += d * (cap_off(s, az, el) * (1.0 - 0.5 * s.real) - Skull::get().off(p));
            }
            m.verts.push(m.at.len());
            m.at.push(p);
            m.uv.push(on_cap(az, el));
            comes.push(az);
        }
    }
    for r in 0..rows as u32 {
        for c in 0..cols as u32 {
            let at = |r: u32, c: u32| r * cols as u32 + c % cols as u32;
            let [a, b, c, d] = [at(r, c), at(r, c + 1), at(r + 1, c + 1), at(r + 1, c)];
            m.indices.extend([a, b, c]);
            if r + 1 < rows as u32 {
                m.indices.extend([a, c, d]);
            }
        }
    }
    let mut k = 0;
    for (j, g) in s.groups.iter().enumerate() {
        let (n, a) = (g.along, g.over + 1);
        let span = (g.to - g.from) / (g.n.max(2) - 1) as f32;
        let line_at = |i: f32, k: usize| if g.tuft > 0.0 { tuft(s, g, k, i as usize) } else { line(s, g, g.from + i * span, k) };
        if g.joined {
            let first = m.verts.len() as u32;
            for i in 0..g.n {
                for (r, p) in line_at(i as f32, 1000 + i).into_iter().enumerate() {
                    m.verts.push(m.at.len());
                    m.at.push(p);
                    comes.push(if g.drape > 0.0 && g.locks > 0 { one_way(g.from + i as f32 * span, g.goes_behind(0.0)) } else { g.from + i as f32 * span });
                    let (from, to) = sheets(s);
                    m.uv.push(on_sheet((g.from + i as f32 * span - from) / (to - from), r as f32 / (n - 1) as f32));
                }
            }
            for c in 0..g.n as u32 - 1 {
                for r in 0..n as u32 - 1 {
                    let at = |c: u32, r: u32| first + c * n as u32 + r;
                    let [a, b, c, d] = [at(c, r), at(c, r + 1), at(c + 1, r + 1), at(c + 1, r)];
                    m.indices.extend([a, b, c, a, c, d]);
                }
            }
            continue;
        }
        for i in 0..g.n {
            let p = line_at(i as f32, k);
            let down = if g.tuft > 0.0 { round(p[0]).0 } else { g.from + i as f32 * span };
            // As wide as it is to the next ones.
            let sides = [line_at(i as f32 - 0.5, k), line_at(i as f32 + 0.5, k)];
            let own = if g.tuft > 0.0 {
                // The longer the broader, and small low down.
                (0.6 + 0.9 * hash(k as u32 * 23 + 3, 733)) * (0.6 + 0.4 * smooth(20.0, 58.0, round(p[0]).1))
            } else {
                0.88 + 0.24 * hash(k as u32, 55 + j as u32)
            };
            let (first, vert) = (m.at.len(), m.verts.len() as u32);
            for i in 0..n {
                let t = i as f32 / (n - 1) as f32;
                let along = (p[(i + 1).min(n - 1)] - p[i.saturating_sub(1)]).normalize_or(Vec3::NEG_Y);
                let o = out(p[i]);
                let side = along.cross(o).normalize_or(Vec3::X);
                let up = side.cross(along);
                let point = if g.drape > 0.0 {
                    // Broad almost to its end, and round there.
                    (1.0 - ((t - 1.0 + g.point) / g.point).max(0.0).powf(1.8)).max(0.0).powf(0.8).max(0.05)
                } else if g.point > 0.0 { 1.0 - smooth(1.0 - g.point, 1.0, t).powf(1.3) * 0.96 } else { 1.0 };
                let room = if g.tuft > 0.0 { 0.1 * (0.6 + 0.4 * smooth(0.0, 0.3, t)) } else { (sides[0][i].distance(sides[1][i]) * 0.5).clamp(0.03, 0.3) };
                // Long locks are as broad where they hang, however close together.
                let room = if g.drape > 0.0 { room + (if g.loose > 0.0 { 0.034 } else { 0.2 } - room) * smooth(MIDDLE.y + 0.5, MIDDLE.y - 0.8, p[i].y) } else { room };
                let w = room * g.wide * own * point;
                let h = w * g.thick * smooth(0.0, 0.2, t) * if g.tuft > 0.0 { 1.0 } else { 1.0 - 0.8 * smooth(52.0, 74.0, round(p[i]).1) };
                for j in 0..a {
                    let x = j as f32 / (a - 1) as f32 * 2.0 - 1.0;
                    m.verts.push(m.at.len());
                    let mut q = p[i] + side * x * w + up * (h * (1.0 - x * x) - 0.01 * x * x);
                    if g.tuft == 0.0 && (g.low.is_none() || g.crown > 0.0) {
                        // Its edges come down on the cap, but where it hangs and at a tip that stands off.
                        let (az, el) = round(q);
                        let down = if g.low.is_some() { smooth(1.0, 0.7, t) } else { smooth(25.0, 50.0, el) };
                        q -= (q - MIDDLE).normalize() * (Skull::get().off(q) - cap_off(s, az, el) + 0.015).max(0.0) * down * x * x;
                    }
                    m.at.push(q);
                    m.uv.push(if s.real > 0.0 { on_picture(STRIPS, strip(k), t, j as f32 / (a - 1) as f32) } else { on_picture(count(s), k, t, j as f32 / (a - 1) as f32) });
                    // Those at its edges come down beside those in its middle.
                    let az = if g.tuft > 0.0 { down } else { down - x * span * 0.5 };
                    comes.push(if g.drape > 0.0 {
                        // All of a long one is before the shoulder, or behind it.
                        let (down, az) = ((down + 180.0).rem_euclid(360.0) - 180.0, (az + 180.0).rem_euclid(360.0) - 180.0);
                        let far = if down.abs() > BEHIND { az.abs().max(BEHIND + 0.1) } else { az.abs().min(BEHIND - 0.1) };
                        far * az.signum()
                    } else {
                        az
                    });
                }
            }
            debug_assert_eq!(first + n * a, m.at.len());
            for i in 0..n as u32 - 1 {
                for j in 0..a as u32 - 1 {
                    let at = |i: u32, j: u32| vert + i * a as u32 + j;
                    let [a, b, c, d] = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
                    m.indices.extend([a, d, b, b, d, c]);
                }
            }
            k += 1;
        }
    }
    comes.iter_mut().for_each(|az| *az = (*az + 180.0).rem_euclid(360.0) - 180.0);
    (m, comes)
}

/// How many strips of strands are drawn, which all of them share: the last two of a few hairs.
const STRIPS: usize = 14;

fn strip(k: usize) -> usize {
    let r = hash(k as u32, 611);
    if k % 8 == 5 { STRIPS - 1 - (r * 2.0) as usize % 2 } else { (r * (STRIPS - 2) as f32) as usize % (STRIPS - 2) }
}

/// The strands of a strip at a place on it: how light they are, and how much of it they cover.
fn hairs(k: usize, t: f32, over: f32) -> (f32, f32) {
    let few = k >= STRIPS - 2;
    let many = if few { 6 } else { 24 };
    let (mut light, mut cover, mut front) = (0.8, 0.0f32, -1.0);
    for j in 0..many {
        let at = |n: u32| hash((j * 31 + k * 977) as u32 + n * 131, 919);
        let from = (j as f32 + 0.1 + 0.8 * at(1)) / many as f32;
        // They draw together and part again on their way.
        let x = 0.5 + (from - 0.5) * (0.92 - 0.3 * t * at(2)) + 0.035 * ((t * (2.0 + 3.0 * at(3)) + at(4) * 6.3).sin() - (at(4) * 6.3).sin());
        let (begin, end) = (0.1 * at(5), 1.0 - 0.5 * at(6).powf(1.6));
        let wide = (0.011 + 0.019 * at(7)) * smooth(end, end - 0.35, t).max(0.35);
        let a = smooth(wide + 0.011, wide - 0.009, (over - x).abs()) * smooth(begin, begin + 0.05, t) * smooth(end, end - 0.04, t);
        if a > 0.05 && at(8) * a > front {
            front = at(8) * a;
            light = 0.74 + 0.34 * at(9) + 0.1 * (t * 9.0 + at(10) * 6.0).sin() * at(11);
        }
        cover = cover.max(a);
    }
    (light, cover)
}

const N: usize = 1024;
/// The cap's part of the picture is this wide and high; the locks lie beside it and under it.
const CAP: f32 = 640.0;
/// How far down from its top (degrees) that goes.
const DOWN: f32 = 139.0;

/// Where on the picture a place on the cap is: as seen from straight above, flattened out.
fn on_cap(az: f32, el: f32) -> Vec2 {
    let r = (90.0 - el) / DOWN * (CAP * 0.5 - 3.0);
    let a = az.to_radians();
    (Vec2::splat(CAP * 0.5) + Vec2::new(a.sin(), a.cos()) * r) / N as f32
}

fn at_cap(x: f32, y: f32) -> (f32, f32) {
    let d = Vec2::new(x, y) - CAP * 0.5;
    (d.x.atan2(d.y).to_degrees(), 90.0 - d.length() / (CAP * 0.5 - 3.0) * DOWN)
}

/// Where a place on the sheet is, beside the cap: across it and down it.
fn on_sheet(over: f32, t: f32) -> Vec2 {
    Vec2::new(CAP + 2.0 + over * (N as f32 - CAP - 4.0), 2.0 + t * (CAP - 4.0)) / N as f32
}

/// How high a lock's part is, in two columns under those.
fn high(locks: usize) -> f32 {
    ((N as f32 - CAP) / locks.div_ceil(2).max(1) as f32).min(56.0)
}

fn on_picture(locks: usize, k: usize, t: f32, over: f32) -> Vec2 {
    let (h, wide) = (high(locks), N as f32 / 2.0);
    Vec2::new((k % 2) as f32 * wide + 2.0 + t * (wide - 4.0), CAP + (k / 2) as f32 * h + 1.5 + over * (h - 3.0)) / N as f32
}

fn lock_at(x: f32, y: f32, locks: usize) -> (usize, f32, f32) {
    let (h, wide) = (high(locks), N as f32 / 2.0);
    let (c, r) = ((x / wide).floor(), ((y - CAP) / h).floor());
    ((r as usize * 2 + c as usize).min(locks.max(1) - 1), ((x - c * wide - 2.0) / (wide - 4.0)).clamp(0.0, 1.0), ((y - CAP - r * h - 1.5) / (h - 3.0)).clamp(0.0, 1.0))
}

/// How open to the light each place is.
fn open(m: &Made) -> Vec<f32> {
    let mut n = vec![Vec3::ZERO; m.at.len()];
    let mut much = vec![0.0f32; m.at.len()];
    for t in m.indices.as_chunks::<3>().0 {
        let t = t.map(|i| m.verts[i as usize]);
        let x = (m.at[t[1]] - m.at[t[0]]).cross(m.at[t[2]] - m.at[t[0]]);
        t.iter().for_each(|v| { n[*v] += x; much[*v] += x.length() / 6.0 });
    }
    let of = |i: usize| {
        let (p, n) = (m.at[i], n[i].normalize_or_zero());
        let over: f32 = m.at.iter().zip(&much).map(|(q, much)| {
            let d = *q - p;
            let far = d.length();
            if far >= 0.35 || far < 0.02 { 0.0 } else { (d.dot(n) / far - 0.12).max(0.0) * (1.0 - far / 0.35) * much }
        }).sum();
        1.0 / (1.0 + over * 22.0)
    };
    crate::paint::spread(&m.uv, &m.indices, &m.verts.iter().map(|v| of(*v)).collect::<Vec<_>>(), N)
}

/// Strands along the way it is combed at a place on the cap, 0 to 1: specks smeared along it.
fn strand(s: &Style, p: Vec3) -> f32 {
    let speck = |p: Vec3, size: f32| {
        let q = p / size;
        let c = q.floor();
        let f = q - c;
        let f = f * f * (3.0 - 2.0 * f);
        let at = |x: i32, y: i32, z: i32| hash((c.x as i32 + x).wrapping_mul(7919) as u32 ^ ((c.z as i32 + z).wrapping_mul(104_729) as u32), (c.y as i32 + y) as u32);
        let l = |a: f32, b: f32, t: f32| a + (b - a) * t;
        let face = |z: i32| l(l(at(0, 0, z), at(1, 0, z), f.x), l(at(0, 1, z), at(1, 1, z), f.x), f.y);
        l(face(0), face(1), f.z)
    };
    let (mut sum, mut many) = (0.0, 0.0);
    for back in [1.0f32, -1.0] {
        let mut q = p;
        for i in 0..30 {
            if i > 0 || back > 0.0 {
                let w = 1.0 - i as f32 / 32.0;
                sum += (speck(q, 0.06) * 0.35 + speck(q + 9.0, 0.02) * 0.65) * w;
                many += w;
            }
            q += combed(s, q) * back * 0.019;
            q -= out(q) * Skull::get().off(q);
        }
    }
    ((sum / many - 0.5) * 7.5 + 0.5).clamp(0.0, 1.0)
}

/// Lighter strands: some narrow and some broad, each from somewhere near the root to somewhere
/// before the end, finer as it goes. `v`: across them, about one to each.
fn lights(v: f32, t: f32, seed: u32) -> f32 {
    let at = |i: i32, n: u32| hash((i + 512) as u32 * 13 + n, seed + 401);
    (-1..=1).map(|n| {
        let i = v.floor() as i32 + n;
        if at(i, 0) > 0.72 {
            return 0.0;
        }
        let there = smooth(0.25 * at(i, 1) - 0.05, 0.25 * at(i, 1) + 0.2, t) * smooth(0.55 + 0.4 * at(i, 2), 0.15 + 0.3 * at(i, 2), t);
        let wide = (0.08 + 0.5 * at(i, 3).powi(2)) * (0.35 + 0.65 * there);
        let x = (v - i as f32 - 0.15 - 0.7 * at(i, 4) - 0.06 * (t * 6.0 + at(i, 5) * 6.0).sin()) / wide;
        (1.0 - x * x).max(0.0) * there * (0.45 + 0.55 * at(i, 6))
    }).sum()
}

/// Each pixel of a square `side` wide, from as many threads as there are.
fn each<T: Copy + Default + Send>(side: usize, of: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let mut all = vec![T::default(); side * side];
    let many = std::thread::available_parallelism().map_or(8, |n| n.get());
    // Row by row in turn: some rows take far longer than others.
    let mut parts: Vec<Vec<(usize, &mut [T])>> = (0..many).map(|_| vec![]).collect();
    all.chunks_mut(side).enumerate().for_each(|(y, row)| parts[y % many].push((y, row)));
    std::thread::scope(|t| {
        for part in parts {
            let of = &of;
            t.spawn(move || part.into_iter().for_each(|(y, row)| row.iter_mut().enumerate().for_each(|(x, p)| *p = of(y * side + x))));
        }
    });
    all
}

/// Where on the skull each pixel of the cap's part is, if it is on it.
fn cap_at() -> &'static [Option<Vec3>] {
    static AT: OnceLock<Vec<Option<Vec3>>> = OnceLock::new();
    AT.get_or_init(|| each(CAP as usize, |i| {
        let (az, el) = at_cap((i % CAP as usize) as f32 + 0.5, (i / CAP as usize) as f32 + 0.5);
        (el >= -50.0).then(|| on_skull(az, el))
    }))
}

/// The strands on the cap. They take the longest of all and depend only on how it is combed, so
/// the last are kept: other sliders then answer at once.
fn cap_strands(s: &Style) -> Arc<Vec<f32>> {
    type Combed = [f32; 5];
    static LAST: Mutex<Vec<(Combed, Arc<Vec<f32>>)>> = Mutex::new(vec![]);
    let key = [s.part.unwrap_or(9.0), s.lean, s.across, s.forward, s.back];
    let kept = || LAST.lock().unwrap().iter().find(|x| x.0 == key).map(|x| x.1.clone());
    kept().unwrap_or_else(|| {
        let at = cap_at();
        let new = Arc::new(each(CAP as usize, |i| at[i].map_or(0.0, |p| strand(s, p))));
        let mut last = LAST.lock().unwrap();
        last.truncate(3);
        last.insert(0, (key, new.clone()));
        new
    })
}

pub(crate) fn picture(s: &Style) -> image::RgbaImage {
    if let Some(cut) = &s.groom {
        return crate::groom::picture(cut);
    }
    let open = open(&made(s).0);
    let lightest = 255.0 / crate::wear::LIGHTEST;
    let locks = if s.real > 0.0 { STRIPS } else { count(s) };
    let (at, combed) = (cap_at(), cap_strands(s));
    let pixel = |i: usize| -> [u8; 4] {
        let (x, y) = ((i % N) as f32 + 0.5, (i / N) as f32 + 0.5);
        let light = 0.45 + 0.55 * open[i].clamp(0.0, 1.0);
        let (l, a) = if x < CAP && y < CAP {
            let (az, i) = (at_cap(x, y).0, (i / N) * CAP as usize + i % N);
            let Some(p) = at[i] else { return [0, 0, 0, 0] };
            let hair = combed[i];
            let mut l = 0.98 - 0.3 * s.real + s.stripes * (1.0 - 0.45 * s.real) * (hair - 0.5) * 0.42 * (0.35 + 0.65 * smooth(0.6, 3.0, there(s, p)));
            if let Some(part) = s.part {
                let d = p - MIDDLE;
                l *= 1.0 - 0.35 * (-((d.x - part) / 0.05).powi(2)).exp() * smooth(-0.4, 0.0, d.z);
            }
            // The edge goes strand by strand.
            // Down the neck in a few uneven points, which stay soft where the picture is cut hard.
            let points = crate::hairdo::thread(az * 0.11 + 3.0) * 0.7 + hair * 0.3;
            let behind = smooth(98.0, 125.0, az.abs());
            (l, smooth(0.0, 1.0, there(s, p) * 1.1 + (hair + (points - hair) * behind - 0.55) * (0.9 - 0.35 * behind)))
        } else if y < CAP {
            let (over, t) = (((x - CAP - 2.0) / (N as f32 - CAP - 4.0)).clamp(0.0, 1.0), ((y - 2.0) / (CAP - 4.0)).clamp(0.0, 1.0));
            let (from, to) = sheets(s);
            // The sheet that is there, or the nearest.
            let az = from + over * (to - from);
            let off = |g: &Group| (g.from - az).max(az - g.to);
            let Some(g) = s.groups.iter().filter(|g| g.joined).min_by(|a, b| off(a).total_cmp(&off(b))) else { return [0, 0, 0, 0] };
            // A strand wanders a little on its way down.
            let v = over * (to - from) / 4.5 + 0.12 * (t * 5.0 + over * 40.0).sin();
            let hair = crate::hairdo::thread(v * 1.1) * 0.4 + crate::hairdo::thread(v * 3.3 + 7.0) * 0.35 + crate::hairdo::thread(v * 8.0 + 31.0) * 0.25;
            let mut l = 0.95 + s.stripes * ((hair - 0.5) * 0.2 + 0.3 * lights(over * (to - from) / 8.0 + 0.1 * (t * 4.0).sin(), t, 3));
            l *= 0.86 + 0.14 * smooth(0.0, 0.2, t);
            l *= 1.0 - 0.1 * smooth(0.75, 1.0, t);
            if let Some((_, x)) = within(g, az) {
                // Dark between one lock and the next, and whole to their ends.
                l *= 1.0 - 0.42 * x.abs().powi(7) * smooth(0.02, 0.2, t);
                let l = (l * light * lightest).clamp(0.0, 255.0) as u8;
                return [l, l, l, 255];
            }
            // Its ends and its two edges go strand by strand.
            let ends = if g.feather > 0.0 { (1.0 - t) / g.feather } else { 1.0 };
            let edge = if to - from < 200.0 { over.min(1.0 - over) / 0.12 + smooth(0.6, 0.2, t) } else { 1.0 };
            // Not hair by hair, which is noise where the picture is cut hard: a few larger points.
            let points = crate::hairdo::thread(v * 0.42 + 11.0) * 0.8 + hair * 0.2;
            let points = points + (crate::hairdo::thread(v * 9.0 + 3.0) - points) * s.real;
            l *= 1.0 - 0.22 * s.real;
            (l, smooth(0.0, 1.0, ends.min(edge) * 1.3 + (points - 0.5) * 1.3))
        } else {
            let (k, t, over) = lock_at(x, y, locks);
            if s.real > 0.0 {
                let (l, a) = hairs(k, t, over);
                // Dark at the roots, which lie under the rest.
                let l = (l * (0.6 + 0.42 * smooth(0.0, 0.45, t)) * lightest).clamp(0.0, 255.0) as u8;
                return [l, l, l, (a * 255.0) as u8];
            }
            let x = over * 2.0 - 1.0;
            let v = k as f32 * 37.3;
            let hair = crate::hairdo::thread(over * 7.0 + v) * 0.6 + crate::hairdo::thread(over * 17.0 + v + 5.0) * 0.4;
            let mut l = 0.96 + s.stripes * ((hair - 0.5) * 0.2 + 0.26 * lights(over * 2.4 + k as f32 * 5.0, t, 9));
            l *= if s.solid { 1.0 - 0.12 * x * x - 0.45 * x.powi(8) } else { 1.0 - 0.2 * x * x };
            l *= 0.8 + 0.2 * smooth(0.0, 0.25, t);
            // Its end goes strand by strand too.
            let ends = if s.solid { 1.0 } else { smooth(0.0, 1.0, (1.0 - t) / 0.09 + (hair - 0.5) * 1.3) };
            (l * (0.97 + 0.06 * hash(k as u32, 7)), ends)
        };
        let l = (l * light * lightest).clamp(0.0, 255.0) as u8;
        [l, l, l, (a * 255.0) as u8]
    };
    let px = each(N, pixel).into_flattened();
    image::RgbaImage::from_raw(N as u32, N as u32, px).unwrap()
}

/// For each pixel of that picture, where it is across the strands (one is about 1 wide) and along
/// them: they are drawn already, but turn grey one by one.
pub(crate) fn strands(s: &Style) -> Vec<(f32, f32)> {
    if s.groom.is_some() {
        return crate::groom::strands();
    }
    let locks = if s.real > 0.0 { STRIPS } else { count(s) };
    let (from, to) = sheets(s);
    (0..N * N).map(|i| {
        let (x, y) = ((i % N) as f32 + 0.5, (i / N) as f32 + 0.5);
        if x < CAP && y < CAP {
            let (az, el) = at_cap(x, y);
            (az * 0.25, (90.0 - el) / 40.0)
        } else if y < CAP {
            let (over, t) = ((x - CAP - 2.0) / (N as f32 - CAP - 4.0), (y - 2.0) / (CAP - 4.0));
            (over * (to - from) / 4.5 + 0.12 * (t * 5.0 + over * 40.0).sin(), t * 3.0)
        } else {
            let (k, t, over) = lock_at(x, y, locks);
            (over * 7.0 + k as f32 * 37.3, t * 3.0)
        }
    }).collect()
}

/// What a place on the hair moves with: the head, and what hangs lower the neck and then the chest.
/// It stands in for bones of its own.
pub(crate) fn held(p: Vec3) -> ([u16; 4], wundur_render::glam::Vec4) {
    let body = Body::get();
    let of = |n: &str| body.joint(n).expect("a joint") as u16;
    let down = MIDDLE.y - p.y;
    let chest = smooth(1.0, 2.3, down);
    let neck = smooth(0.55, 1.5, down) * (1.0 - chest);
    ([of("mixamorig:Head"), of("mixamorig:Neck"), of("mixamorig:Spine2"), 0], wundur_render::glam::Vec4::new(1.0 - neck - chest, neck, chest, 0.0))
}

/// What of the body (three of its points, and how much of each) a place hangs from: the head,
/// where `on` it is, and lower down the neck and then the chest or the back it lies on.
pub(crate) fn hangs(p: Vec3, on: usize, long: bool) -> Option<([usize; 3], Vec3)> {
    static SKIN: OnceLock<Vec<usize>> = OnceLock::new();
    let down = MIDDLE.y - p.y;
    if down < 0.5 {
        return None;
    }
    let body = Body::get();
    let skin = SKIN.get_or_init(|| {
        let part = &body.parts[0];
        let mut all: Vec<usize> = body.indices[part.start..part.start + part.len].iter().map(|i| body.verts[*i as usize] as usize).collect();
        all.sort_unstable();
        all.dedup();
        all.retain(|v| (1.5..MIDDLE.y - 0.9).contains(&body.base[*v].y) && body.base[*v].x.abs() < 1.9);
        all
    });
    let near = |to: Vec3, below: f32| {
        skin.iter().copied().filter(|v| body.base[*v].y < below).min_by(|a, b| body.base[*a].distance_squared(to).total_cmp(&body.base[*b].distance_squared(to))).expect("skin there")
    };
    let o = Vec3::new(p.x, 0.0, p.z - MIDDLE.z).normalize_or(Vec3::NEG_Z);
    let neck = near(Vec3::new(o.x * 0.55, MIDDLE.y - 1.35, MIDDLE.z - 0.1 + o.z * 0.55), f32::MAX);
    // Long hair by a few places alone: before the chest on each side, and behind it.
    let chest = near(if !long { p } else if p.z > MIDDLE.z - 0.3 { Vec3::new(0.9 * p.x.signum(), MIDDLE.y - 2.7, 3.0) } else { Vec3::new(0.0, MIDDLE.y - 2.6, -3.0) }, MIDDLE.y - 1.5);
    let c = smooth(1.1, 1.9, down);
    let n = smooth(0.5, 1.2, down) * (1.0 - c);
    Some(([on, neck, chest], Vec3::new(1.0 - n - c, n, c)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Human, Settings, Wear};

    fn worn(id: &str, with: &[(&str, f32)]) -> wundur_render::gltf::Prim {
        let mut h = Human::new(with.iter().fold(Settings::default(), |s, (id, v)| s.with(id, *v)));
        h.dress(&Wear::default().with("hair", id));
        let i = 1 + h.slots().position(|s| s == "hair").unwrap();
        h.model.meshes[0].prims[i].clone()
    }

    /// In tufts, short hair ends all over the place over the head but not in it, and what hangs stays
    /// as it was; longer at the sides, more of it is before the ears.
    #[test]
    fn short_hair_is_in_tufts() {
        let on = |id: &str, with: &[(&str, f32)]| worn(id, &[&[("cut_real", 1.0), ("cut_detail", 0.4)], with].concat());
        let plain = on("base_crop", &[]);
        let tufts = on("base_crop", &[("cut_tufts", 1.0), ("cut_sides", 1.0)]);
        let high = |p: &wundur_render::gltf::Prim| p.positions.iter().map(|p| p.y).fold(0.0, f32::max);
        assert!(high(&tufts) > high(&plain) + 0.003, "{} over {}", high(&tufts), high(&plain));
        assert!(tufts.positions.iter().chain(tufts.normals.as_ref().unwrap()).all(|p| p.is_finite()));
        assert!(tufts.indices.len() / 3 < 16_000, "{}", tufts.indices.len() / 3);
        assert!(on("base_bob", &[]).positions == on("base_bob", &[("cut_tufts", 1.0), ("cut_sides", 1.0)]).positions);
        let long = on("base_crop", &[("cut_sides", 1.0)]);
        assert!(long.positions != plain.positions);
    }

    /// However all its sliders are, it is light and whole, and what is on the skull is out of it.
    #[test]
    fn it_is_light_and_out_of_the_head() {
        const ALL: [&str; 11] = ["cut_length", "cut_volume", "cut_part", "cut_fringe", "cut_lift", "cut_fade", "cut_wave", "cut_ends", "cut_uneven", "cut_locks", "cut_strands"];
        for (id, _) in KINDS {
            for n in 0..14u32 {
                let set: Vec<(&str, f32)> = ALL.iter().enumerate().map(|(i, s)| (*s, match n { 0 => 0.0, 1 => 1.0, 2 => -1.0, _ => (hash(n, i as u32) * 2.0 - 1.0).round() })).collect();
                let s = set.iter().fold(Settings::default(), |s, (id, v)| s.with(id, *v));
                let (m, comes) = made(&Style::of(id, &Asked::of(&s)));
                let many = m.indices.len() / 3;
                let most = match (id, n) { ("base_swept", _) => 8500, ("base_waves", 0) => 3000, ("base_waves", _) => 4800, (_, 0) => 2000, _ => 3000 };
                assert!((900..most).contains(&many), "{id} {set:?}: {many} triangles");
                assert!(comes.len() == m.at.len() && comes.iter().all(|a| a.abs() <= 180.1) && m.uv.len() == m.verts.len());
                assert!(m.uv.iter().all(|p| p.min_element() >= 0.0 && p.max_element() <= 1.0), "{id} {set:?}: off its picture");
                assert!(m.at.iter().all(|p| p.is_finite() && p.distance(MIDDLE) < match id { "base_waves" => 7.5, SWEPT => 4.5, _ => 3.2 }), "{id} {set:?}");
                let inside = m.at.iter().filter(|p| p.y > MIDDLE.y && Skull::get().off(**p) < -0.03).count();
                assert!(inside * 25 < m.at.len(), "{id} {set:?}: {inside} of {} in the head", m.at.len());
            }
        }
    }

    /// Swept locks of loose strands are as many as was asked for (at the least detail as many as it
    /// takes to cover them), out of the head and off its shaved side, whichever that is and however
    /// they are cut, drawn or not.
    #[test]
    fn combed_locks_keep_to_their_side() {
        std::thread::scope(|t| for (detail, most, ink) in [(0.1, 18_000, 0.0), (0.5, 21_000, 0.0), (1.0, 62_000, 0.0), (0.1, 18_000, 0.6), (0.5, 21_000, 0.6)] {
            t.spawn(move || for (id, v) in [("cut_strays", 1.0), ("cut_strays", 0.0), ("cut_volume", 1.0), ("cut_wave", 1.0), ("cut_length", -1.0), ("cut_locks", 1.0), ("cut_uneven", 1.0)] {
                let s = Settings::default().with("cut_real", 1.0).with("cut_detail", detail).with("cut_toned", 0.25).with("ink", ink).with(id, v);
                let style = Style::of(SWEPT, &Asked::of(&s));
                assert!(style.groom.as_ref().is_some_and(|c| c.fine > 0.0 && (c.toned > 0.0) == (ink > 0.0)));
                let (m, comes) = made(&style);
                let what = format!("{detail} {ink} {id} {v}");
                let many = m.indices.len() / 3;
                assert!((8_000..most).contains(&many), "{what}: {many} triangles");
                assert!(comes.len() == m.at.len() && m.uv.len() == m.verts.len() && m.indices.iter().all(|i| (*i as usize) < m.verts.len()), "{what}");
                assert!(m.uv.iter().all(|p| p.min_element() >= 0.0 && p.max_element() <= 1.0), "{what}: off its picture");
                assert!(m.at.iter().all(|p| p.is_finite() && p.distance(MIDDLE) < 4.5), "{what}");
                let drawn: std::collections::HashSet<usize> = m.indices.iter().map(|i| m.verts[*i as usize]).collect();
                let inside = drawn.iter().filter(|i| m.at[**i].y > MIDDLE.y && Skull::get().off(m.at[**i]) < -0.03).count();
                assert!(inside * 25 < drawn.len(), "{what}: {inside} of {} in the head", drawn.len());
                let shaved = drawn.iter().filter(|i| { let p = m.at[**i]; p.x < -0.55 && p.y < 7.8 && (0.0..0.9).contains(&p.z) }).count();
                assert!(shaved == 0, "{what}: {shaved} on the shaved side");
            });
        });
        // Worn the other way round it is the same on the other side.
        let worn = |mirror: f32| {
            let mut h = Human::new(Settings::default().with("cut_real", 1.0).with("cut_detail", 0.5).with("cut_toned", 0.25).with("hair_mirror", mirror));
            h.dress(&Wear::default().with("hair", SWEPT));
            let i = 1 + h.slots().position(|s| s == "hair").unwrap();
            h.model.meshes[0].prims[i].positions.clone()
        };
        let (one, other) = (worn(0.0), worn(1.0));
        let left = |at: &[Vec3]| at.iter().filter(|p| p.x > 0.0).count() as f32 / at.len() as f32;
        assert!(left(&one) > 0.55 && (left(&one) + left(&other) - 1.0).abs() < 0.02, "{} and {}", left(&one), left(&other));
    }

    /// In every style each kind of hair is whole: no line round the cards its strands are on, and a
    /// cartoon's curls are round.
    #[test]
    fn hair_goes_with_every_style() {
        use wundur_render::gltf::Alpha;
        std::thread::scope(|t| for style in &crate::kinds::STYLES {
            t.spawn(move || for id in ["base_crop", "base_bob", "base_waves"] {
                let own = Settings::default().with("masculine", 0.0).with("cut_real", 1.0);
                let tris = |s: Settings| {
                    let mut h = Human::new(style.look().on(s));
                    h.dress(&Wear::default().with("hair", id));
                    h.paint();
                    let at = 1 + h.slots().position(|s| s == "hair").unwrap();
                    let hair = h.model.meshes[0].prims[at].clone();
                    assert!(hair.positions.iter().all(|p| p.is_finite()), "{} {id}", style.id);
                    let bottom = hair.positions.len();
                    for p in h.model.meshes[0].prims[h.things()..].iter().filter(|p| p.positions.len() == bottom) {
                        let m = &h.model.materials[p.material.unwrap()];
                        assert!(h.settings().of("toon_hair") > 0.0 && h.settings().of("cut_curl") < PUFFS || m.base_tex.is_some() && matches!(m.alpha, Alpha::Mask(_)), "{} {id}: a line round its cards", style.id);
                    }
                    hair.indices.len() / 3
                };
                let (straight, curly) = (tris(own), tris(own.with("cut_curl", 1.0)));
                assert!(straight != curly, "{} {id}: {curly} either way", style.id);
                assert!(curly < 5200, "{} {id}: {curly}", style.id);
            });
        });
    }

    /// Drawn big, what hangs is one sheet all round with no gap where it parts at the shoulder,
    /// and short enough to be kept whole in a file.
    #[test]
    fn big_hair_is_closed() {
        for id in ["base_bob", "base_waves"] {
            for (locks, long) in [(0.0, 0.0), (1.0, 1.0), (-1.0, -1.0)] {
                let s = Settings::default().with("toon_hair", 1.0).with("cut_locks", locks).with("cut_length", long);
                let style = Style::of(id, &Asked::of(&s));
                assert!(style.groups.iter().all(|g| g.joined && g.locks >= 2), "{id}");
                let tris = made(&style).0.indices.len() / 3;
                assert!((900..4400).contains(&tris), "{id}: {tris}");
                let mut to: Vec<&Group> = style.groups.iter().collect();
                to.sort_by(|a, b| a.from.total_cmp(&b.from));
                assert!(to.windows(2).all(|w| w[0].to > w[1].from + 5.0), "{id}: open at the side");
            }
        }
    }

    /// An afro is one round shape, of any size: no parting, no dip on top, and nothing of it before
    /// the face.
    #[test]
    fn an_afro_is_round() {
        let afro = crate::people::haircut("afro").unwrap().on(&crate::people::person("amara").unwrap().instead_of(&crate::CharacterDoc::default())).settings;
        let hair = |id: &str, s: Settings| Style::of(id, &Asked::of(&s)).groom.unwrap().strips();
        // How far out its outline is each way, from side to side over the top and from the forehead
        // to the back: the furthest there against the nearest.
        let uneven = |at: &[Vec3]| {
            let mid = MIDDLE + Vec3::new(0.0, 0.3, -0.2);
            [(Vec3::X, 0), (Vec3::Z, 4)].map(|(across, from)| {
                let mut far = [0.0f32; 12];
                for p in at.iter().map(|p| *p - mid).filter(|p| (*p - across * p.dot(across)).with_y(0.0).length() < 0.35) {
                    let turn = p.y.atan2(p.dot(across)).to_degrees();
                    if (0.0..180.0).contains(&turn) {
                        let i = (turn / 15.0) as usize;
                        far[i] = far[i].max(p.length());
                    }
                }
                let far = &far[from..];
                far.iter().copied().fold(0.0, f32::max) / far.iter().copied().fold(f32::MAX, f32::min)
            })
        };
        let mut last = 0.0;
        for long in [-1.0, 0.1, 1.0] {
            let strips = hair("base_crop", afro.with("cut_length", long));
            let at = &strips.made.at;
            let much = uneven(at);
            assert!(much.iter().all(|u| *u < 1.3), "at {long}: {much:?}");
            let top = at.iter().map(|p| p.y).fold(0.0, f32::max);
            assert!(top > last + 0.15, "{long}: {top} after {last}");
            last = top;
            // (Beside that the cap's corners are lower, with nothing on them.)
            let over: Vec<_> = at.iter().map(|p| round(*p)).filter(|(az, el)| az.abs() < 28.0 && *el < first(*az) - 9.0).collect();
            assert!(over.is_empty(), "before the face at {long}: {over:?}");
        }
        // As it was made before, of a bob, it fell to both sides of a parting.
        let bob = hair("base_bob", afro.with("cut_round", 0.0).with("cut_length", -1.0).with("cut_volume", 1.0));
        assert!(uneven(&bob.made.at)[0] > 1.4, "{:?}", uneven(&bob.made.at));
    }

    /// Each slider changes each of them, and set back it is as it was.
    #[test]
    fn every_slider_changes_it_and_back() {
        std::thread::scope(|t| for (id, _) in KINDS {
            t.spawn(move || {
                let mut h = Human::new(Settings::default());
                h.dress(&Wear::default().with("hair", id));
                let i = 1 + h.slots().position(|s| s == "hair").unwrap();
                let look = |h: &mut Human| {
                    h.paint();
                    let image = h.model.materials[i].base_tex.as_ref().unwrap().image.unwrap();
                    let p = &h.model.meshes[0].prims[i];
                    (p.positions.clone(), p.indices.len(), h.model.images[image].as_ref().unwrap().levels[0].2.clone())
                };
                let was = look(&mut h);
                for sl in crate::SLIDERS.iter().filter(|s| s.group == "Hair shape" && !["cut_swing", "cut_tones", "cut_before", "cut_shave", "cut_sweep", "cut_bind", "cut_twist", "cut_gel", "cut_spikes", "cut_spike_size", "cut_coarse", "cut_frizz", "cut_round", "cut_across", "cut_bangs", "cut_detail", "cut_strays", "cut_toned", "cut_line", "cut_tufts", "cut_sides", "hair_swing"].contains(&s.id)) {
                    for at in [sl.min, sl.max].into_iter().filter(|at| *at != sl.usual) {
                        // Where its side is shaved, and to which side it goes, are the undercut's own; and
                        // painted strands are for hair that isn't of strands, as it always is.
                        // (And only long hair is wavy as it comes.)
                        if at < 0.0 && sl.id == "cut_wave" || id == SWEPT && ["cut_part", "cut_fade", "cut_strands", "cut_real"].contains(&sl.id) {
                            continue;
                        }
                        h.set(Settings::default().with(sl.id, at));
                        assert!(look(&mut h) != was, "{} at {at} on {id}", sl.id);
                    }
                }
                h.set(Settings::default());
                assert!(look(&mut h) == was, "{id} and back");
                // The tones are those of single strands.
                let real = Settings::default().with("cut_real", 1.0);
                h.set(real);
                let was = look(&mut h);
                h.set(real.with("cut_tones", 0.0));
                assert!(look(&mut h) != was, "cut_tones on {id}");
                for much in ["cut_across", "cut_bangs", "cut_detail", "cut_strays", "cut_round"] {
                    // None of them does anything to locks laid by hand; only
                    // what hangs has a fringe to lay across.
                    // And only short hair stands out all round.
                    let hangs = ["base_bob", "base_waves"].contains(&id);
                    let does = id != SWEPT && match much { "cut_across" | "cut_bangs" => hangs, "cut_round" => !hangs, _ => true };
                    h.set(real.with(much, 1.0));
                    assert!(look(&mut h) != was || !does, "{much} on {id}");
                }
                h.set(real.with("cut_gel", 1.0));
                assert!(look(&mut h) != was, "cut_gel on {id}");
                for (kind, much) in [("cut_curl", 0.6), ("cut_coarse", -1.0), ("cut_coarse", 1.0), ("cut_frizz", 1.0)] {
                    h.set(real.with(kind, much));
                    assert!(look(&mut h) != was, "{kind} at {much} on {id}");
                }
                h.set(real.with("cut_spikes", 1.0));
                let spiky = look(&mut h);
                assert!(spiky != was, "cut_spikes on {id}");
                h.set(real.with("cut_spikes", 1.0).with("cut_spike_size", 1.0));
                assert!(look(&mut h) != spiky, "cut_spike_size on {id}");
                // And they can be combed by hand.
                for tool in [crate::comb::Tool::Comb, crate::comb::Tool::Lift, crate::comb::Tool::Spike, crate::comb::Tool::Gel] {
                    let stroke = crate::comb::Stroke { tool, size: 25.0, at: vec![[40.0, 40.0], [0.0, 60.0], [-40.0, 40.0]] };
                    h.set(real.comb(crate::comb::Combed::of(&[stroke])));
                    assert!(look(&mut h) != was, "{tool:?} on {id}");
                }
                if id == "base_waves" {
                    h.set(real);
                    let was = look(&mut h);
                    h.set(real.with("cut_before", 0.8));
                    assert!(look(&mut h) != was, "cut_before on {id}");
                    h.set(real.with("cut_bind", 1.0));
                    let bound = look(&mut h);
                    h.set(real.with("cut_wave", -1.0));
                    assert!(look(&mut h) != was, "straight {id}");
                    assert!(bound != was, "cut_bind on {id}");
                    h.set(real.with("cut_bind", 1.0).with("cut_twist", 1.0));
                    assert!(look(&mut h) != bound, "cut_twist on {id}");
                    h.set(real.with("cut_shave", -1.0));
                    let shaved = look(&mut h);
                    h.set(real.with("cut_shave", -1.0).with("cut_sweep", 1.0));
                    assert!(shaved != was && look(&mut h) != shaved, "cut_shave and cut_sweep on {id}");
                }
                h.set(real);
                assert!(look(&mut h) == was, "{id} of strands and back");
            });
        });
    }

    /// Of the same cut, curls hang shorter and take up more room, coarse hair stands further out
    /// than fine, and no kind has locks that stick out by themselves.
    #[test]
    fn each_kind_of_hair_falls_its_own_way() {
        let all = std::thread::scope(|t| {
            [("cut_curl", 0.0), ("cut_curl", 0.55), ("cut_curl", 1.0), ("cut_coarse", -1.0), ("cut_coarse", 1.0), ("cut_frizz", 1.0)].map(|k| t.spawn(move || worn("base_waves", &[("masculine", 0.0), ("cut_real", 1.0), k]).positions)).map(|h| h.join().unwrap())
        });
        let low = |p: &Vec<Vec3>| p.iter().map(|p| p.y).fold(f32::MAX, f32::min);
        let high = |p: &Vec<Vec3>| p.iter().map(|p| p.y).fold(0.0, f32::max);
        // Half of what is beside the head is wider than this.
        let wide = |p: &Vec<Vec3>| {
            let top = high(&all[0]);
            let mut x: Vec<f32> = p.iter().filter(|p| (top - 0.2..top - 0.1).contains(&p.y)).map(|p| p.x.abs()).collect();
            x.sort_by(f32::total_cmp);
            (x[x.len() / 2], x[x.len() * 9 / 10], x[x.len() - 1])
        };
        let [plain, curly, coily, fine, coarse, frizzy] = &all;
        assert!(low(curly) > low(plain) + 0.05 && low(coily) > low(curly) + 0.04, "{} {} {}", low(plain), low(curly), low(coily));
        assert!(high(coily) > high(plain) + 0.01, "{} {}", high(plain), high(coily));
        assert!(wide(coily).1 > wide(plain).1 + 0.004, "{:?} {:?}", wide(plain), wide(coily));
        assert!(wide(coarse).0 > wide(fine).0 + 0.002, "{:?} {:?}", wide(fine), wide(coarse));
        for (name, p) in [("plain", plain), ("curly", curly), ("coily", coily), ("fine", fine), ("coarse", coarse), ("frizzy", frizzy)] {
            let w = wide(p);
            assert!(w.2 < w.1 + 0.035, "{name}: {w:?}");
        }
    }

    /// Longer hangs lower, a fringe comes down the forehead, and a fade leaves less at the sides.
    #[test]
    fn its_sliders_do_what_they_say() {
        let low = |id: &str, with: &[(&str, f32)], on: fn(&Vec3) -> bool| { let p = worn(id, with); p.positions.iter().copied().filter(on).map(|p| p.y).fold(f32::MAX, f32::min) };
        let [short, usual, long] = [-1.0, 0.0, 1.0].map(|l| low("base_bob", &[("cut_length", l)], |_| true));
        assert!(short > usual + 0.03 && usual > long + 0.04, "{short} {usual} {long}");
        for (id, _) in KINDS {
            // (Swept, it comes down beside the face.)
            let front = |f: f32| low(id, &[("cut_fringe", f)], if id == SWEPT { |p| p.z > 0.08 } else { |p| p.x.abs() < 0.03 && p.z > 0.08 });
            assert!(front(1.0) < front(0.0) - 0.012, "{id}: {} {}", front(0.0), front(1.0));
        }
        let side = |f: f32| low("base_crop", &[("cut_fade", f)], |p| p.x.abs() > 0.06);
        assert!(side(1.0) > side(0.0) + 0.02, "{} {}", side(0.0), side(1.0));
    }

    /// Short hair moves with the head; the ends of a long bob go with the neck and the
    /// chest they lie on.
    #[test]
    fn what_hangs_low_goes_with_the_neck() {
        let head = Body::get().joint("mixamorig:Head").unwrap() as u16;
        let share = |id: &str, l: f32| { let p = worn(id, &[("cut_length", l)]); p.joints.unwrap().iter().zip(p.weights.unwrap()).map(|(j, w)| if j[0] == head { w.x } else { 0.0 }).fold(1.0, f32::min) };
        // (The nape goes a little with the neck.)
        assert!(share("base_crop", 0.0) > 0.6 && share("base_side_part", 1.0) > 0.6);
        assert!(share("base_bob", 1.0) < 0.5);
    }

    /// Drawn in ink, hair can be of many strips with one line round it, and neither is there before
    /// it is asked for; a file has what a game's own material needs only when that is asked for.
    #[test]
    fn inked_hair_can_be_of_many_strips_with_one_line_round_it() {
        for id in [SWEPT, "base_bob"] {
            let ink = Settings::default().with("cut_real", 1.0).with("ink", 0.6).with("painted", 0.6).with("outline", 0.3).with("cut_detail", 0.5);
            let of = |s: Settings| {
                let mut h = Human::new(s);
                h.dress(&Wear::default().with("hair", id));
                h.paint();
                h
            };
            let count = |h: &Human, line: bool| h.model.meshes[0].prims.iter().filter(|p| p.material.is_some_and(|m| h.model.materials[m].lit == if line { wundur_render::gltf::Lit::Line } else { wundur_render::gltf::Lit::Toned })).map(|p| p.indices.len() / 3).sum::<usize>();
            let plain = of(ink.with("cut_line", 1.0));
            assert_eq!((count(&plain, true), count(&plain, false)), (0, 0), "{id}");
            let mut toned = of(ink.with("cut_toned", 0.3));
            assert_eq!(count(&toned, true), 0, "{id}");
            // Locks laid by hand are thick, and take twice as many to cover.
            assert!(if id == SWEPT { 19_000..21_000 } else { 9_000..11_000 }.contains(&count(&toned, false)), "{id}: {}", count(&toned, false));
            assert!(count(&of(ink.with("cut_toned", 0.3).with("cut_line", 1.0)), true) > 5000, "{id}");
            for hair in [false, true] {
                let o = crate::export::Options { triangles: None, texture: 64, clips: vec![], fit: false, speech: false, faces: Some(vec![]), capture: false, hair, helpers: true };
                let m = crate::export::model(&mut toned, &crate::Clips::built_in(), None, &o);
                let told: Vec<_> = m.meshes.iter().flat_map(|m| &m.prims).filter(|p| !p.told.is_empty()).collect();
                assert_eq!(told.len(), usize::from(hair), "{id}");
                assert!(told.iter().all(|p| p.told.len() == 4 && p.told.iter().all(|t| t.len() == p.positions.len() && t.iter().all(|v| v.is_finite()))), "{id}");
            }
        }
    }
}
