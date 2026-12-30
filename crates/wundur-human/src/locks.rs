//! The undercut drawn again as separate locks: each is a middle line from the edge of the
//! shaved side over the top to the left, a rounded blade laid along it that ends in a point,
//! and its own strip of the picture. They are laid out on the packed body's head, in its
//! lengths (decimetres), as [`crate::hairdo`] is.

use std::sync::OnceLock;

use wundur_render::glam::{Vec2, Vec3};

use crate::hairdo::{MIDDLE, Made, Shape, smooth};

/// Places along a lock, and round it.
const ALONG: usize = 34;
pub(crate) const ROUND: usize = 14;

/// A place a lock's middle line goes through.
#[derive(Clone, Copy)]
enum At {
    /// On the skull: round it and up (degrees), and how far off the skin.
    Skull(f32, f32, f32),
    /// Hanging: round the head, how high, and how far out from the line through its middle.
    Hangs(f32, f32, f32),
}
use At::{Hangs, Skull};

struct Lock {
    line: &'static [At],
    /// Half as wide and half as thick as it is at its fullest.
    wide: f32,
    thick: f32,
    /// How far it waves to each side, and where in the wave it starts.
    wave: f32,
    turn: f32,
    /// How its end turns by itself: in (-1) or out (1).
    ends: f32,
    /// How much it goes with the hairline and the front lock's sliders.
    front: f32,
}

const fn lock(line: &'static [At], (wide, thick): (f32, f32), (wave, turn): (f32, f32), ends: f32, front: f32) -> Lock {
    Lock { line, wide, thick, wave, turn, ends, front }
}

/// From the front to the back: those that hang longest, the shorter ones over them, and a few
/// close to the skin that fill in behind.
const LOCKS: [Lock; 22] = [
    // The front lock: across the forehead in one sweep, past the brow, and down by the cheek.
    lock(&[Skull(-64.0, 37.0, 0.0), Skull(-42.0, 39.0, 0.19), Skull(-14.0, 37.0, 0.257), Skull(10.0, 31.0, 0.266), Skull(29.0, 20.0, 0.237), Hangs(45.0, 7.35, 0.98), Hangs(54.0, 6.85, 0.97), Hangs(57.0, 6.2, 0.9)], (0.28, 0.166), (0.05, 0.1), 0.0, 1.0),
    lock(&[Skull(-78.0, 40.0, 0.0), Skull(-52.0, 49.0, 0.234), Skull(-10.0, 52.0, 0.312), Skull(26.0, 42.0, 0.312), Skull(48.0, 24.0, 0.257), Hangs(60.0, 7.3, 1.16), Hangs(67.0, 6.8, 1.18), Hangs(68.0, 6.32, 1.02)], (0.3, 0.175), (0.1, 0.3), 0.2, 0.6),
    lock(&[Skull(-91.0, 42.0, 0.0), Skull(-66.0, 60.0, 0.265), Skull(10.0, 66.0, 0.335), Skull(54.0, 42.0, 0.312), Skull(68.0, 22.0, 0.265), Hangs(78.0, 7.25, 1.24), Hangs(84.0, 6.85, 1.27), Hangs(82.0, 6.4, 1.12)], (0.3, 0.184), (0.13, 0.0), -0.3, 0.2),
    lock(&[Skull(-102.0, 44.0, 0.0), Skull(-88.0, 68.0, 0.273), Skull(50.0, 72.0, 0.343), Skull(80.0, 40.0, 0.312), Skull(86.0, 20.0, 0.265), Hangs(95.0, 7.2, 1.24), Hangs(100.0, 6.85, 1.27), Hangs(100.0, 6.5, 1.28)], (0.3, 0.184), (0.13, 0.45), 0.6, 0.0),
    lock(&[Skull(-113.0, 45.0, 0.0), Skull(-118.0, 68.0, 0.273), Skull(98.0, 70.0, 0.335), Skull(103.0, 40.0, 0.296), Skull(106.0, 18.0, 0.257), Hangs(112.0, 7.2, 1.23), Hangs(117.0, 6.8, 1.2), Hangs(115.0, 6.4, 1.04)], (0.3, 0.184), (0.13, 0.1), -0.2, 0.0),
    lock(&[Skull(-122.0, 45.0, 0.0), Skull(-142.0, 63.0, 0.257), Skull(132.0, 62.0, 0.312), Skull(125.0, 36.0, 0.273), Skull(124.0, 14.0, 0.242), Hangs(129.0, 7.15, 1.2), Hangs(134.0, 6.8, 1.15), Hangs(132.0, 6.45, 1.08)], (0.3, 0.184), (0.13, 0.5), 0.5, 0.0),
    lock(&[Skull(-130.0, 43.0, 0.0), Skull(-157.0, 54.0, 0.234), Skull(158.0, 52.0, 0.273), Skull(145.0, 28.0, 0.234), Skull(142.0, 8.0, 0.211), Hangs(145.0, 7.1, 1.14), Hangs(147.0, 6.75, 1.02), Hangs(143.0, 6.33, 0.9)], (0.3, 0.175), (0.12, 0.1), 0.0, 0.0),
    lock(&[Skull(-138.0, 38.0, 0.0), Skull(-166.0, 42.0, 0.179), Skull(172.0, 33.0, 0.211), Skull(160.0, 12.0, 0.187), Skull(158.0, -6.0, 0.172), Hangs(160.0, 7.05, 1.04), Hangs(159.0, 6.72, 0.92), Hangs(151.0, 6.33, 0.8)], (0.29, 0.166), (0.11, 0.55), 0.2, 0.0),
    // Over them, shorter.
    lock(&[Skull(-71.0, 41.0, 0.02), Skull(-44.0, 51.0, 0.4), Skull(-4.0, 55.0, 0.5), Skull(32.0, 42.0, 0.5), Skull(48.0, 24.0, 0.43), Hangs(58.0, 7.5, 1.24), Hangs(64.0, 7.15, 1.24)], (0.27, 0.18), (0.06, 0.2), 0.3, 0.7),
    lock(&[Skull(-85.0, 44.0, 0.02), Skull(-58.0, 63.0, 0.44), Skull(26.0, 68.0, 0.54), Skull(60.0, 42.0, 0.5), Skull(68.0, 22.0, 0.43), Hangs(76.0, 7.45, 1.31), Hangs(80.0, 7.05, 1.32)], (0.28, 0.19), (0.08, 0.5), -0.2, 0.2),
    lock(&[Skull(-97.0, 46.0, 0.02), Skull(-80.0, 73.0, 0.45), Skull(72.0, 73.0, 0.55), Skull(84.0, 42.0, 0.5), Skull(88.0, 20.0, 0.44), Hangs(94.0, 7.4, 1.34), Hangs(97.0, 6.98, 1.38)], (0.28, 0.19), (0.1, 0.1), 0.7, 0.0),
    lock(&[Skull(-107.0, 47.0, 0.02), Skull(-112.0, 74.0, 0.45), Skull(106.0, 71.0, 0.52), Skull(104.0, 40.0, 0.47), Skull(105.0, 18.0, 0.42), Hangs(110.0, 7.45, 1.32), Hangs(113.0, 7.1, 1.32)], (0.28, 0.19), (0.09, 0.4), -0.1, 0.0),
    lock(&[Skull(-117.0, 47.0, 0.02), Skull(-138.0, 68.0, 0.42), Skull(136.0, 65.0, 0.48), Skull(126.0, 36.0, 0.43), Skull(124.0, 14.0, 0.38), Hangs(128.0, 7.35, 1.29), Hangs(130.0, 6.93, 1.3)], (0.28, 0.19), (0.1, 0.05), 0.6, 0.0),
    lock(&[Skull(-126.0, 45.0, 0.02), Skull(-154.0, 58.0, 0.37), Skull(156.0, 54.0, 0.43), Skull(145.0, 30.0, 0.38), Skull(143.0, 8.0, 0.33), Hangs(146.0, 7.25, 1.21), Hangs(148.0, 6.9, 1.18)], (0.27, 0.18), (0.1, 0.5), 0.2, 0.0),
    // Thin ones, loose between.
    lock(&[Skull(-100.0, 46.0, 0.0), Skull(-106.0, 70.0, 0.4), Skull(92.0, 70.0, 0.44), Skull(96.0, 36.0, 0.38), Skull(97.0, 14.0, 0.36), Hangs(101.0, 7.05, 1.3), Hangs(103.0, 6.62, 1.36)], (0.11, 0.09), (0.08, 0.2), 0.9, 0.0),
    lock(&[Skull(-134.0, 41.0, 0.0), Skull(-160.0, 48.0, 0.32), Skull(163.0, 42.0, 0.38), Skull(152.0, 18.0, 0.34), Skull(152.0, 0.0, 0.3), Hangs(155.0, 6.95, 1.12), Hangs(157.0, 6.55, 1.08)], (0.11, 0.09), (0.12, 0.7), 0.8, 0.0),
    // Behind, close to the skin.
    lock(&[Skull(36.0, 50.0, 0.1), Skull(52.0, 30.0, 0.14), Hangs(62.0, 7.3, 1.0), Hangs(66.0, 6.6, 0.92)], (0.28, 0.1), (0.03, 0.0), -0.2, 0.0),
    lock(&[Skull(62.0, 55.0, 0.12), Skull(76.0, 30.0, 0.16), Hangs(84.0, 7.3, 1.04), Hangs(87.0, 6.6, 1.0)], (0.3, 0.1), (0.03, 0.3), -0.2, 0.0),
    lock(&[Skull(88.0, 55.0, 0.12), Skull(98.0, 30.0, 0.16), Hangs(104.0, 7.3, 1.04), Hangs(106.0, 6.6, 0.96)], (0.3, 0.1), (0.03, 0.6), -0.2, 0.0),
    lock(&[Skull(112.0, 55.0, 0.12), Skull(118.0, 30.0, 0.16), Hangs(122.0, 7.3, 1.06), Hangs(123.0, 6.6, 0.94)], (0.3, 0.1), (0.03, 0.1), -0.2, 0.0),
    lock(&[Skull(138.0, 50.0, 0.12), Skull(138.0, 25.0, 0.16), Hangs(140.0, 7.25, 1.06), Hangs(140.0, 6.6, 0.88)], (0.3, 0.1), (0.03, 0.4), -0.2, 0.0),
    lock(&[Skull(162.0, 40.0, 0.1), Skull(154.0, 15.0, 0.14), Hangs(152.0, 7.2, 1.04), Hangs(148.0, 6.65, 0.84)], (0.24, 0.1), (0.03, 0.8), -0.2, 0.0),
];

/// A lock of the varied front. They are drawn from a picture seen from the front, in lengths
/// between the pupils from the middle between them: to the person's left, up, and forward.
struct Drawn {
    /// Which lock it is with no variety: from [`LOCKS`], or one that isn't there then.
    was: usize,
    line: &'static [[f32; 3]],
    /// Half as wide and half as thick as it is at its fullest.
    wide: f32,
    thick: f32,
    /// How far it is rolled about its line at its root, half way and at its end (degrees).
    roll: [f32; 3],
    /// How far along the light lies on it: a bend that is seen.
    light: f32,
    /// How much it goes with the front lock's sliders.
    front: f32,
}

const DRAWN: [Drawn; 12] = [
    // The short one that ends by the eye, over all others.
    Drawn { was: 0, line: &[[-0.54, 1.1, -0.45], [-0.36, 1.24, -0.1], [-0.06, 1.26, 0.1], [0.22, 1.11, 0.22], [0.45, 0.85, 0.29], [0.61, 0.46, 0.3], [0.57, 0.06, 0.3]], wide: 0.27, thick: 0.16, roll: [25.0, 5.0, 0.0], light: 0.4, front: 1.0 },
    // The long one past the cheek: under the next one, and over it further down.
    Drawn { was: 8, line: &[[-0.5, 1.08, -0.33], [-0.56, 1.42, -0.22], [-0.12, 1.56, -0.1], [0.35, 1.38, 0.0], [0.7, 1.0, -0.02], [0.87, 0.5, 0.12], [0.89, 0.0, 0.2], [0.86, -0.35, 0.14], [1.0, -0.75, 0.2], [1.07, -1.1, 0.22], [0.82, -1.42, 0.1]], wide: 0.2, thick: 0.13, roll: [40.0, 10.0, -10.0], light: 0.66, front: 0.7 },
    Drawn { was: 1, line: &[[-0.56, 1.1, -0.36], [-0.68, 1.5, -0.3], [-0.2, 1.82, -0.17], [0.3, 1.6, 0.0], [0.8, 1.13, 0.02], [1.08, 0.6, -0.1], [1.1, 0.1, -0.2], [1.03, -0.35, -0.08], [1.15, -0.75, -0.02], [1.15, -1.12, -0.12]], wide: 0.26, thick: 0.15, roll: [40.0, 12.0, 0.0], light: 0.42, front: 0.5 },
    Drawn { was: 9, line: &[[-0.6, 1.13, -0.42], [-0.8, 1.5, -0.45], [-0.42, 1.92, -0.5], [0.2, 1.96, -0.42], [0.8, 1.55, -0.38], [1.15, 1.03, -0.3], [1.31, 0.5, -0.2], [1.25, 0.05, -0.3], [1.27, -0.35, -0.46], [1.42, -0.7, -0.4], [1.4, -1.0, -0.28], [1.19, -1.26, -0.32]], wide: 0.17, thick: 0.14, roll: [40.0, 15.0, 0.0], light: 0.76, front: 0.3 },
    // The widest, over the top and down outside.
    Drawn { was: 2, line: &[[-0.66, 1.16, -0.48], [-0.88, 1.6, -0.6], [-0.1, 1.99, -0.68], [0.5, 1.82, -0.55], [1.02, 1.4, -0.5], [1.29, 0.95, -0.6], [1.38, 0.5, -0.75], [1.42, 0.2, -0.75], [1.62, -0.1, -0.6], [1.76, -0.45, -0.6], [1.72, -0.7, -0.72], [1.58, -0.88, -0.85]], wide: 0.32, thick: 0.18, roll: [40.0, 20.0, 0.0], light: 0.36, front: 0.1 },
    // The outer flick: from under that one, and out over it.
    Drawn { was: 14, line: &[[-0.6, 1.3, -0.65], [-0.2, 1.75, -0.9], [0.5, 1.7, -0.95], [1.1, 1.38, -0.95], [1.36, 0.98, -0.9], [1.52, 0.64, -0.8], [1.77, 0.42, -0.85], [1.95, 0.12, -1.0], [1.88, -0.31, -1.05]], wide: 0.16, thick: 0.12, roll: [30.0, 20.0, 0.0], light: 0.72, front: 0.0 },
    // The highest, that goes behind them.
    Drawn { was: 10, line: &[[-0.66, 1.12, -0.62], [-0.92, 1.62, -0.62], [-0.52, 1.95, -0.8], [0.1, 2.28, -0.95], [0.45, 2.18, -1.1], [0.75, 1.97, -1.25], [0.93, 1.5, -1.4], [1.03, 1.0, -1.5], [1.05, 0.5, -1.5]], wide: 0.32, thick: 0.16, roll: [40.0, 15.0, 0.0], light: 0.45, front: 0.0 },
    // The lower bump on their right.
    Drawn { was: 22, line: &[[-0.72, 1.2, -0.85], [-1.04, 1.56, -0.85], [-0.95, 1.82, -1.1], [-0.5, 2.0, -1.35], [0.0, 2.1, -1.55], [0.5, 1.9, -1.75], [0.88, 1.2, -2.0], [1.0, 0.7, -1.95]], wide: 0.28, thick: 0.17, roll: [30.0, 10.0, 0.0], light: 0.33, front: 0.0 },
    // A thin one, loose across the others.
    Drawn { was: 23, line: &[[-0.55, 1.12, -0.35], [-0.76, 1.62, -0.32], [-0.3, 2.0, -0.32], [0.3, 1.8, 0.02], [0.72, 1.3, 0.17], [0.92, 0.85, 0.2], [1.02, 0.4, 0.12]], wide: 0.09, thick: 0.07, roll: [30.0, 10.0, 0.0], light: 0.5, front: 0.4 },
    // Behind those, over the ear and by it, where the outline leaves room.
    Drawn { was: 3, line: &[[-0.9, 1.3, -0.9], [-0.85, 1.65, -1.2], [0.0, 1.95, -1.3], [0.7, 1.65, -1.3], [1.2, 1.05, -1.3], [1.42, 0.5, -1.2], [1.48, 0.1, -1.15], [1.44, -0.3, -1.35], [1.3, -0.72, -1.3], [1.1, -1.0, -1.15]], wide: 0.28, thick: 0.12, roll: [30.0, 10.0, 0.0], light: 0.62, front: 0.0 },
    Drawn { was: 16, line: &[[0.7, 1.2, -0.85], [1.08, 0.75, -0.85], [1.2, 0.2, -0.95], [1.22, -0.3, -0.9], [1.15, -0.7, -1.0], [1.02, -1.0, -0.95]], wide: 0.22, thick: 0.09, roll: [0.0, 0.0, 0.0], light: 0.6, front: 0.0 },
    Drawn { was: 17, line: &[[0.6, 1.4, -1.7], [1.15, 0.9, -1.75], [1.42, 0.35, -1.65], [1.45, -0.1, -1.7], [1.32, -0.6, -1.8], [1.1, -1.05, -1.7]], wide: 0.27, thick: 0.1, roll: [0.0, 0.0, 0.0], light: 0.55, front: 0.0 },
];
/// How many locks there are with those.
const ALL: usize = LOCKS.len() + 2;

/// A place on the outside of the hair, as the pictures of its sides and back show it, in the same
/// lengths: how far back or to their left, how high, and how far out from there.
#[derive(Clone, Copy)]
enum Seen {
    /// Seen from their left: back, up.
    Left(f32, f32, f32),
    /// Seen from behind: to their left, up.
    Back(f32, f32, f32),
    /// Seen from their right: back, up.
    Right(f32, f32, f32),
}
use Seen::{Back, Left, Right};

/// A lock of the full sides and back.
struct Side {
    /// Which lock it is without them, as [`Drawn::was`].
    was: usize,
    line: &'static [Seen],
    wide: f32,
    thick: f32,
    /// How far along the light lies on it.
    light: f32,
    /// Whether it lies under the others, close to the skin, to fill in between them.
    under: bool,
}
const fn side(was: usize, (wide, thick): (f32, f32), light: f32, line: &'static [Seen]) -> Side {
    Side { was, line, wide, thick, light, under: false }
}
const fn under(was: usize, (wide, thick): (f32, f32), line: &'static [Seen]) -> Side {
    Side { was, line, wide, thick, light: 0.5, under: true }
}

/// The sides and back as drawn: broad waves that lie over each other, from the edge of the
/// shaved side over the top and down to the jaw.
const SIDES: [Side; 22] = [
    // Their left, short ones over the others, from the top.
    side(24, (0.34, 0.15), 0.6, &[Left(-0.1, 1.5, -0.12), Left(0.08, 1.72, -0.03), Left(0.42, 1.6, 0.05), Left(0.68, 1.3, 0.13), Left(0.78, 0.92, 0.17)]),
    side(25, (0.38, 0.16), 0.6, &[Right(0.75, 1.35, 0.0), Right(0.6, 1.85, 0.05), Left(0.65, 1.98, 0.04), Left(1.05, 1.68, 0.06), Left(1.38, 1.3, 0.13), Left(1.46, 0.78, 0.17)]),
    side(4, (0.38, 0.16), 0.62, &[Right(1.2, 1.35, 0.0), Right(1.15, 1.95, 0.05), Left(1.25, 2.1, 0.03), Left(1.62, 1.72, 0.06), Left(1.9, 1.4, 0.13), Left(1.9, 1.0, 0.17)]),
    // Under those, long, in waves.
    side(26, (0.38, 0.15), 0.55, &[Left(0.5, 1.5, -0.08), Left(0.95, 1.22, -0.02), Left(1.24, 0.82, 0.03), Left(1.22, 0.42, 0.04), Left(1.18, 0.04, 0.03)]),
    side(27, (0.35, 0.15), 0.45, &[Left(0.35, 1.3, -0.1), Left(0.72, 1.0, -0.04), Left(0.88, 0.62, 0.0), Left(0.72, 0.2, 0.02), Left(0.55, -0.18, 0.03), Left(0.5, -0.48, 0.03), Left(0.58, -0.74, 0.03)]),
    side(5, (0.43, 0.17), 0.5, &[Left(1.5, 1.45, -0.06), Left(1.72, 1.0, 0.0), Left(1.98, 0.62, 0.02), Left(2.2, 0.28, 0.02), Left(2.1, -0.12, 0.0)]),
    side(11, (0.38, 0.16), 0.5, &[Left(1.42, 0.8, -0.08), Left(1.52, 0.32, -0.02), Left(1.8, 0.0, 0.02), Left(1.92, -0.32, 0.02), Left(1.7, -0.7, 0.02)]),
    side(28, (0.38, 0.16), 0.45, &[Left(1.1, 0.6, -0.1), Left(0.97, 0.1, -0.03), Left(1.12, -0.32, 0.0), Left(1.38, -0.62, 0.02), Left(1.36, -0.92, 0.02), Left(1.12, -1.2, 0.02)]),
    side(29, (0.34, 0.15), 0.5, &[Left(0.85, 0.2, -0.12), Left(0.7, -0.2, -0.05), Left(0.76, -0.6, 0.0), Left(0.86, -0.92, 0.0), Left(0.74, -1.24, 0.0), Left(0.57, -1.52, -0.02)]),
    side(30, (0.28, 0.13), 0.5, &[Left(1.15, -0.4, -0.12), Left(1.2, -0.8, -0.06), Left(1.1, -1.18, -0.03), Left(0.68, -1.5, -0.04)]),
    side(31, (0.28, 0.13), 0.5, &[Left(1.7, -0.1, -0.12), Left(1.82, -0.5, -0.05), Left(1.72, -0.82, -0.02), Left(1.42, -1.1, -0.02)]),
    // The back, from the edge round to the left.
    side(12, (0.34, 0.16), 0.4, &[Right(1.4, 1.42, 0.0), Right(1.5, 1.8, 0.05), Back(0.0, 1.88, 0.03), Back(0.55, 1.62, 0.06), Back(0.88, 1.15, 0.1), Back(0.92, 0.65, 0.14), Back(0.8, 0.12, 0.17)]),
    side(6, (0.35, 0.17), 0.4, &[Right(1.62, 1.28, 0.0), Right(1.9, 1.48, 0.05), Back(-0.3, 1.5, 0.05), Back(0.1, 1.22, 0.07), Back(0.3, 0.78, 0.1), Back(0.26, 0.3, 0.14), Back(0.12, -0.2, 0.17)]),
    side(7, (0.31, 0.16), 0.45, &[Right(1.8, 1.05, 0.0), Right(2.1, 1.12, 0.05), Back(-0.3, 0.92, 0.05), Back(-0.03, 0.5, 0.06), Back(-0.1, 0.05, 0.06), Back(0.0, -0.4, 0.05), Back(0.3, -0.75, 0.04), Back(0.3, -1.2, 0.03)]),
    side(13, (0.38, 0.16), 0.45, &[Back(0.5, 1.1, -0.08), Back(0.62, 0.6, -0.01), Back(0.52, 0.1, 0.02), Back(0.62, -0.35, 0.03), Back(0.92, -0.75, 0.04), Back(0.98, -1.1, 0.04), Back(0.72, -1.42, 0.02)]),
    side(15, (0.34, 0.15), 0.5, &[Back(1.0, 0.8, -0.08), Back(1.08, 0.3, 0.0), Back(1.05, -0.1, 0.0), Back(1.24, -0.42, 0.03), Back(1.34, -0.7, 0.04), Back(1.2, -1.0, 0.03)]),
    side(18, (0.27, 0.13), 0.5, &[Back(0.4, -0.2, -0.12), Back(0.52, -0.65, -0.04), Back(0.6, -1.05, -0.02), Back(0.36, -1.42, -0.02)]),
    side(19, (0.23, 0.12), 0.5, &[Back(0.05, -0.2, -0.12), Back(0.02, -0.65, -0.03), Back(0.12, -1.08, -0.01), Back(0.32, -1.48, -0.03)]),
    // Under them all.
    under(20, (0.5, 0.1), &[Right(0.9, 1.5, -0.05), Left(0.95, 1.95, -0.08), Left(1.0, 1.4, -0.12), Left(1.05, 0.6, -0.16), Left(1.0, -0.2, -0.16), Left(1.0, -0.95, -0.16)]),
    under(21, (0.5, 0.1), &[Right(1.45, 1.5, -0.05), Left(1.5, 1.85, -0.08), Left(1.7, 1.4, -0.12), Left(1.75, 0.6, -0.16), Left(1.7, -0.1, -0.16), Left(1.55, -0.85, -0.16)]),
    under(32, (0.5, 0.1), &[Right(1.6, 1.4, -0.05), Back(0.2, 1.65, -0.08), Back(0.75, 1.3, -0.12), Back(0.72, 0.6, -0.16), Back(0.72, -0.1, -0.16), Back(0.7, -0.95, -0.16)]),
    under(33, (0.42, 0.1), &[Right(1.75, 1.2, -0.05), Back(-0.25, 1.3, -0.08), Back(0.12, 1.0, -0.12), Back(0.22, 0.6, -0.16), Back(0.22, -0.1, -0.16), Back(0.32, -0.9, -0.16)]),
];
/// How many locks there are with those too.
const MOST: usize = 34;

/// How far back the locks of the varied front hang with full sides, seen from their left: how
/// high, and where. From in front they are the same.
const HANG: [(usize, &[(f32, f32)]); 9] = [
    (0, &[(0.06, 0.0), (0.46, -0.06), (0.85, -0.17), (1.1, -0.18)]),
    (8, &[(-1.42, 0.42), (-0.9, 0.42), (-0.35, 0.2), (0.1, 0.0), (0.5, -0.04), (1.0, 0.04)]),
    (1, &[(-1.12, 0.6), (-0.6, 0.5), (0.0, 0.26), (0.6, 0.24), (1.13, 0.15)]),
    (9, &[(-1.26, 0.95), (-0.7, 0.92), (0.0, 0.6), (0.6, 0.58), (1.2, 0.4)]),
    (2, &[(-0.88, 1.6), (-0.45, 1.55), (0.0, 1.35), (0.6, 1.3), (1.2, 0.95)]),
    (14, &[(-0.31, 1.85), (0.1, 1.75), (0.5, 1.7), (1.0, 1.45), (1.4, 1.2)]),
    (10, &[(0.5, 1.85), (1.0, 1.9), (1.5, 1.8), (2.0, 1.35)]),
    (22, &[(0.7, 2.3), (1.2, 2.2), (1.9, 1.75)]),
    (3, &[(-1.0, 1.3), (0.0, 1.25), (1.0, 1.35)]),
];

/// `(at, value)`s, a line through them.
fn across<const N: usize>(line: &[(f32, [f32; N])], x: f32) -> [f32; N] {
    let i = line.iter().position(|p| p.0 > x).unwrap_or(line.len() - 1).max(1);
    let (a, b) = (&line[i - 1], &line[i]);
    let k = ((x - a.0) / (b.0 - a.0)).clamp(0.0, 1.0);
    std::array::from_fn(|n| a.1[n] + (b.1[n] - a.1[n]) * k)
}

/// The outside of the hair at each height: how far it goes to their left, to their right, to the
/// front and to the back, from the line through the middle of the head.
const SHELL: [(f32, [f32; 4]); 14] = [
    (-1.5, [0.88, 0.8, 0.95, 0.95]), (-1.2, [1.0, 0.85, 1.05, 1.0]), (-0.9, [1.14, 0.9, 1.15, 1.05]), (-0.6, [1.26, 1.0, 1.25, 1.15]), (-0.3, [1.32, 1.08, 1.3, 1.32]),
    (0.0, [1.38, 1.14, 1.35, 1.44]), (0.3, [1.38, 1.18, 1.35, 1.5]), (0.6, [1.34, 1.18, 1.4, 1.5]), (0.9, [1.3, 1.16, 1.5, 1.46]), (1.2, [1.22, 1.1, 1.65, 1.34]),
    (1.5, [1.1, 1.0, 1.6, 1.12]), (1.7, [0.95, 0.9, 1.45, 0.9]), (1.9, [0.72, 0.72, 1.1, 0.68]), (2.15, [0.34, 0.4, 0.6, 0.4]),
];
/// How far back that line is.
const AXIS: f32 = 1.3;

/// Where a place on it is, as [`Drawn::line`] has them.
fn on_shell(at: Seen) -> [f32; 3] {
    let y = match at { Left(_, y, _) | Back(_, y, _) | Right(_, y, _) => y };
    let [left, right, front, back] = across(&SHELL, y);
    const POWER: f32 = 2.3;
    let rest = |k: f32| (1.0 - k.abs().min(0.985).powf(POWER)).powf(1.0 / POWER);
    let (x, z, off) = match at {
        Left(b, _, off) => (left * rest((b - AXIS) / if b > AXIS { back } else { front }), AXIS - b, off),
        Right(b, _, off) => (-right * rest((b - AXIS) / if b > AXIS { back } else { front }), AXIS - b, off),
        Back(x, _, off) => (x, -back * rest(x / if x > 0.0 { left } else { right }), off),
    };
    // Out from the middle, and up over the top.
    let out = Vec3::new(x, (y - 0.4).max(0.0) * 0.9, z).normalize_or(Vec3::Y) * off;
    [x + out.x, y + out.y, z - AXIS + out.z]
}

/// The outline of that picture: what lies behind the varied front stays inside it, so that it
/// doesn't fill its notch and the gaps between its ends.
const OUTLINE: [[f32; 2]; 17] = [[-1.2, 1.2], [-1.12, 1.6], [-0.95, 1.86], [-0.55, 2.0], [0.1, 2.32], [0.5, 2.15], [0.75, 2.0], [0.92, 1.76], [1.28, 1.45], [1.46, 1.12], [1.5, 0.75], [1.5, 0.3], [1.5, -0.2], [1.38, -0.55], [1.15, -0.9], [0.95, -1.3], [0.8, -1.7]];
const CENTRE: [f32; 2] = [0.0, 0.8];

/// The sliders as the picture was matched with: the varied front is as drawn there.
const AS_DRAWN: Shape = Shape { hairline: -0.5, sweep: 1.0, tip: 0.0, reach: 0.0, ear: 0.0, fade: 0.0, apart: 0.55, flick: 0.5, crown: -0.8, variety: 1.0, sides: 0.0, dots: 0.0, mirror: false, strands: false, sits: crate::hairdo::Sits::sides(-1.0, 0.0) };
/// A length between the pupils, on the packed body.
const LONG: f32 = 0.68;

/// Where a place in the picture is on the packed body, and back.
fn from_picture([x, y, z]: [f32; 3]) -> Vec3 {
    Vec3::new(0.6489 * x - 0.0101, 0.7074 * y - 0.0329 * z + 7.2724, 0.0327 * y + 0.7265 * z + 1.5092)
}
fn on_drawing(p: Vec3) -> [f32; 2] {
    [(p.x + 0.0101) / 0.6489, (p.y - 7.2724 + 0.0329 * (p.z - 1.5092) / 0.7265) / 0.7074]
}

/// `p` moved by `by`, which is in: what hangs goes round the head rather than into it,
/// to the `back` or to the front.
fn moved_in(p: Vec3, by: Vec3, back: bool) -> Vec3 {
    let to = p + by;
    let (r, z) = (p.x.hypot(p.z - MIDDLE.z), p.z - MIDDLE.z);
    let deep = (r * r - to.x * to.x).max(0.0).sqrt() * if back { -1.0 } else { 1.0 };
    Vec3::new(to.x, to.y, MIDDLE.z + z + (deep - z) * smooth(0.0, 0.12, by.length()) * smooth(0.2, -0.2, p.y - MIDDLE.y))
}

/// How far that is outside the outline by `room` more, and which way is in.
fn outside(p: Vec3, room: f32) -> Vec3 {
    let [x, y] = on_drawing(p);
    let d = Vec2::new(x - CENTRE[0], y - CENTRE[1]);
    let cross = |a: Vec2, b: Vec2| a.x * b.y - a.y * b.x;
    for w in OUTLINE.windows(2) {
        let [a, b] = [w[0], w[1]].map(|p| Vec2::new(p[0] - CENTRE[0], p[1] - CENTRE[1]));
        if cross(a, d) <= 0.0 && cross(d, b) <= 0.0 {
            let far = cross(a, b) / cross(d, b - a) - room / d.length().max(1e-3);
            return if far < 1.0 { Vec3::new(-d.x, -d.y, 0.0) * (1.0 - far) * LONG } else { Vec3::ZERO };
        }
    }
    Vec3::ZERO
}

/// Where the middle line of a lock of the varied front goes.
fn drawn_line(l: &Drawn, shape: &Shape) -> Vec<Vec3> {
    let hang = HANG.iter().find(|h| h.0 == l.was).filter(|_| shape.sides > 0.0).map(|h| h.1.iter().map(|p| (p.0, [p.1])).collect::<Vec<_>>());
    let at: Vec<Vec3> = l.line.iter().enumerate().map(|(i, p)| {
        let mut p = *p;
        // Not its root, nor much what is still on its way over the top.
        if let Some(h) = hang.as_ref().filter(|_| i > 1 && p[0] > 0.0) {
            p[2] += (-across(h, p[1])[0] - p[2]) * shape.sides * smooth(0.1, 0.75, p[0]);
        }
        from_picture(p)
    }).collect();
    as_shaped(&at, l.was, l.front, shape)
}

/// The line of a drawn lock through `at`, as `shape` moves it.
fn as_shaped(at: &[Vec3], was: usize, front: f32, shape: &Shape) -> Vec<Vec3> {
    let mut p = through(at, ALONG);
    let number = was as f32;
    let was = p.clone();
    (1..ALONG - 1).for_each(|i| p[i] = was[i] * 0.5 + (was[i - 1] + was[i + 1]) * 0.25);
    let by = |f: fn(&Shape) -> f32| f(shape) - f(&AS_DRAWN);
    for (i, p) in p.iter_mut().enumerate() {
        let t = i as f32 / (ALONG - 1) as f32;
        let (az, el) = crate::hairdo::round(*p);
        // The hairline, and how low it sweeps over the forehead.
        let over = front * smooth(75.0, 40.0, az.abs()) * smooth(62.0, 38.0, el) * smooth(-25.0, 15.0, el);
        let turn = over * (by(|s| s.hairline) * 9.0 - by(|s| s.sweep) * 9.0 * smooth(-20.0, 25.0, az));
        *p = MIDDLE + way(az, el + turn) * (*p - MIDDLE).length() * (1.0 + 0.11 * by(|s| s.crown) * smooth(30.0, 58.0, el) * smooth(0.0, 0.15, t));
        p.y -= by(|s| s.tip) * 0.45 * front * smooth(0.45, 1.0, t);
        // Its end, in or out, and further from the others or closer.
        let end = smooth(0.62, 1.0, t).powf(1.4);
        let flat = Vec3::new(p.x, 0.0, p.z - MIDDLE.z).normalize_or_zero();
        // In only as far as there is room by the head.
        let flick = (by(|s| s.flick) * 0.75).max(-0.38);
        *p += (flat * 0.42 * flick + Vec3::Y * 0.14 * flick.abs()) * end;
        p.x += by(|s| s.apart) * 0.35 * ((number * 0.618).fract() - 0.4) * end;
        let k = if p.x > 0.0 { by(|s| s.sits.left) } else { by(|s| s.sits.right) } * smooth(0.02, 0.22, t);
        p.x *= 1.0 + if p.x > 0.0 { 0.17 } else { 0.25 } * k * smooth(0.95, 1.25, (*p - MIDDLE).length().max(p.x.hypot(p.z - MIDDLE.z)));
    }
    p
}

/// How wide such a lock is along it, of its fullest.
fn drawn_full(t: f32) -> f32 {
    let ends = ((t - 0.58) / 0.42).max(0.0);
    ((0.12 + 0.88 * smooth(-0.04, 0.26, t)) * (1.0 - ends.powf(1.9))).max(if t < 1.0 { 0.05 } else { 0.0 })
}

/// The same for one of the sides: a full round end at its root, which is seen.
fn side_full(t: f32) -> f32 {
    let ends = ((t - 0.55) / 0.45).max(0.0);
    ((0.5 + 0.5 * smooth(0.0, 0.12, t)) * (1.0 - ends.powf(2.1))).max(if t < 1.0 { 0.05 } else { 0.0 })
}

/// Which way is out for its rings: towards who looks at the face as well as off the head.
fn faces(p: Vec3) -> Vec3 {
    (out(p) * 0.75 + Vec3::Z * 0.6 * smooth(-0.2, 0.9, p.z)).normalize_or(Vec3::Y)
}

/// Which way that is from the skull's middle (degrees).
fn way(az: f32, el: f32) -> Vec3 {
    let (a, e) = (az.to_radians(), el.to_radians());
    Vec3::new(a.sin() * e.cos(), e.sin(), a.cos() * e.cos())
}

/// How far the packed head's skin is from the skull's middle, that way: its outside, evened
/// out over the ears.
fn skull(az: f32, el: f32) -> f32 {
    const STEP: f32 = 6.0;
    const W: usize = 60;
    const H: usize = 26;
    static FAR: OnceLock<Vec<f32>> = OnceLock::new();
    let far = FAR.get_or_init(|| {
        let tris = crate::hairdo::skin_tris();
        let hit = |d: Vec3| tris.iter().filter_map(|[a, b, c]| {
            let (e1, e2, s) = (*b - *a, *c - *a, MIDDLE - *a);
            let p = d.cross(e2);
            let det = e1.dot(p);
            let q = s.cross(e1);
            let (u, v) = (s.dot(p) / det, d.dot(q) / det);
            (det.abs() > 1e-9 && u >= 0.0 && v >= 0.0 && u + v <= 1.0).then(|| e2.dot(q) / det)
        }).fold(0.7, f32::max);
        let raw: Vec<f32> = (0..W * H).map(|i| hit(way((i % W) as f32 * STEP, (i / W) as f32 * STEP - 60.0)).min(1.4)).collect();
        (0..W * H).map(|i| {
            let (x, y) = (i % W, i / W);
            let near = [(0, 0, 4.0), (1, 0, 2.0), (W - 1, 0, 2.0), (0, 1, 2.0), (0, usize::MAX, 2.0)];
            near.iter().map(|(dx, dy, k)| raw[y.wrapping_add(*dy).min(H - 1) * W + (x + dx) % W] * k).sum::<f32>() / 12.0
        }).collect()
    });
    let (x, y) = (az.rem_euclid(360.0) / STEP, ((el + 60.0) / STEP).clamp(0.0, H as f32 - 1.001));
    let (i, j, u, v) = (x as usize % W, y as usize, x.fract(), y.fract());
    let at = |i: usize, j: usize| far[j * W + i % W];
    (at(i, j) * (1.0 - u) + at(i + 1, j) * u) * (1.0 - v) + (at(i, j + 1) * (1.0 - u) + at(i + 1, j + 1) * u) * v
}

/// The way out of the head at a place beside it.
fn out(p: Vec3) -> Vec3 {
    (p - Vec3::new(0.0, p.y.min(MIDDLE.y), MIDDLE.z)).normalize_or(Vec3::Y)
}

/// A smooth line through `at`, `n` places evenly along it.
fn through(at: &[Vec3], n: usize) -> Vec<Vec3> {
    let last = at.len() - 1;
    let get = |i: isize| match i {
        -1 => at[0] * 2.0 - at[1],
        i if i as usize > last => at[last] * 2.0 - at[last - 1],
        i => at[i as usize],
    };
    let mut fine = vec![];
    for i in 0..last as isize {
        let [a, b, c, d] = [get(i - 1), get(i), get(i + 1), get(i + 2)];
        // By how far apart they are (centripetal), so that it never loops.
        let t = |p: Vec3, q: Vec3| p.distance(q).sqrt().max(1e-3);
        let (t1, t2, t3) = (t(a, b), t(a, b) + t(b, c), t(a, b) + t(b, c) + t(c, d));
        for k in 0..16 {
            let x = t1 + (t2 - t1) * k as f32 / 16.0;
            let mix = |p: Vec3, q: Vec3, s: f32, e: f32| p + (q - p) * ((x - s) / (e - s));
            let (ab, bc, cd) = (mix(a, b, 0.0, t1), mix(b, c, t1, t2), mix(c, d, t2, t3));
            fine.push(mix(mix(ab, bc, 0.0, t2), mix(bc, cd, t1, t3), t1, t2));
        }
    }
    fine.push(at[last]);
    evenly(&fine, n)
}

fn evenly(line: &[Vec3], n: usize) -> Vec<Vec3> {
    let mut far = vec![0.0];
    line.windows(2).for_each(|p| far.push(far[far.len() - 1] + p[0].distance(p[1])));
    let all = far[far.len() - 1];
    (0..n).map(|i| {
        let d = all * i as f32 / (n - 1) as f32;
        let k = far.partition_point(|f| *f < d).clamp(1, line.len() - 1);
        line[k - 1].lerp(line[k], ((d - far[k - 1]) / (far[k] - far[k - 1]).max(1e-6)).clamp(0.0, 1.0))
    }).collect()
}

/// How wide a lock is along it, from its root (0) to its point (1), of its fullest.
fn full(t: f32) -> f32 {
    let grows = 0.35 + 0.65 * smooth(0.0, 0.15, t);
    let ends = ((t - 0.55) / 0.45).max(0.0);
    grows * (1.0 - ends.powf(1.6)).max(if t < 1.0 { 0.07 } else { 0.0 })
}

/// Where a lock's middle line goes as `shape` says.
fn line(l: &Lock, shape: &Shape) -> Vec<Vec3> {
    let count = l.line.len();
    let at: Vec<Vec3> = l.line.iter().enumerate().map(|(i, at)| match *at {
        Skull(az, el, off) => {
            // The hairline is moved at the front only, and the front lock lies lower.
            let over = smooth(75.0, 40.0, az.abs()) * l.front;
            let el = el + over * (shape.hairline * 11.0 + (1.0 - shape.sweep) * 9.0 * smooth(-20.0, 25.0, az));
            // The crown rises over the edge the hair grows from, which stays.
            let high = 1.0 + if shape.crown > 0.0 { shape.crown * 0.75 } else { shape.crown * 0.6 } * smooth(35.0, 62.0, el);
            MIDDLE + way(az, el) * (skull(az, el) + if i == 0 { off - 0.02 } else { off * high })
        }
        Hangs(az, y, far) => {
            let a = az.to_radians();
            let low = (i + 2).saturating_sub(count) as f32 * 0.5;
            // Not swept across, the front lock hangs further out and back.
            let a = a + l.front * (1.0 - shape.sweep) * 0.22;
            Vec3::new(a.sin() * far, y - shape.tip * 0.45 * low * l.front, MIDDLE.z + a.cos() * far)
        }
    }).collect();
    let mut p = through(&at, ALONG);
    for _ in 0..2 {
        let was = p.clone();
        (1..ALONG - 1).for_each(|i| p[i] = was[i] * 0.5 + (was[i - 1] + was[i + 1]) * 0.25);
    }
    let long: f32 = p.windows(2).map(|p| p[0].distance(p[1])).sum();
    let was = p.clone();
    for i in 0..ALONG {
        let t = i as f32 / (ALONG - 1) as f32;
        let (a, b) = (was[i.saturating_sub(1)], was[(i + 1).min(ALONG - 1)]);
        let (o, along) = (out(was[i]), (b - a).normalize_or(Vec3::NEG_Y));
        let side = along.cross(o).normalize_or_zero();
        // It waves more the further it hangs.
        let much = l.wave * smooth(0.25, 0.7, t) * (1.0 + 0.3 * shape.apart);
        let turn = (t * long / 1.2 + l.turn) * std::f32::consts::TAU;
        p[i] += side * turn.sin() * much + o * (turn + 1.2).sin() * much * 0.35;
        // Further apart, their ends spread and come to different heights.
        let odd = ((l.turn * 7.3).fract() - 0.5) * shape.apart * smooth(0.5, 1.0, t);
        p[i] += side * odd * 0.3 + Vec3::Y * odd * 0.35;
        // Its end, in or out, and up a little as it goes out.
        let end = smooth(0.62, 1.0, t).powf(1.4);
        let flick = (l.ends * (0.35 + 0.3 * shape.apart) + shape.flick * 1.1).clamp(-0.85, 1.7);
        let flat = Vec3::new(o.x, 0.0, o.z).normalize_or_zero();
        p[i] += (flat * 0.42 * flick + Vec3::Y * 0.14 * flick.abs()) * end;
    }
    // Fuller to one side.
    for (i, p) in p.iter_mut().enumerate() {
        // Its root stays, and drawn in, the front lock doesn't go into the face.
        let k = if p.x > 0.0 { shape.sits.left } else { shape.sits.right } * smooth(0.02, 0.22, i as f32 / (ALONG - 1) as f32);
        let k = if k < 0.0 { k * (0.9 - 0.6 * l.front) } else { k };
        p.x *= 1.0 + 0.3 * k * smooth(0.95, 1.25, (*p - MIDDLE).length().max(p.x.hypot(p.z - MIDDLE.z)));
    }
    p
}

/// How many locks there are in it, as `shape` has them.
fn count(shape: &Shape) -> usize {
    if shape.sides > 0.0 { MOST } else if shape.variety > 0.0 { ALL } else { LOCKS.len() }
}

/// The locks as `shape` has them. What it is made of is the same however they lie.
pub(crate) fn made(shape: &Shape) -> Made {
    let mut m = Made { at: vec![], verts: vec![], uv: vec![], indices: vec![] };
    let skin = crate::hairdo::skin();
    // Closed up they overlap; further apart they are narrower and skin and air show between.
    let wide = 1.32 - 0.74 * shape.apart;
    let (v, full_sides) = (shape.variety, shape.sides);
    // Not there without variety or full sides, so that it is then the same mesh as before there
    // were any.
    let locks = count(shape);
    for (k, old) in LOCKS.iter().map(Some).chain([None; MOST - LOCKS.len()]).take(locks).enumerate() {
        let new = DRAWN.iter().find(|d| d.was == k && v > 0.0);
        let on_side = SIDES.iter().find(|d| d.was == k && full_sides > 0.0);
        let mut p = old.map_or(vec![], |l| line(l, shape));
        match new.map(|d| drawn_line(d, shape)) {
            Some(to) if old.is_some() => p.iter_mut().zip(to).for_each(|(p, to)| *p = p.lerp(to, v)),
            Some(to) => p = to,
            // Those behind keep inside the outline.
            None if v > 0.0 && old.is_some() => {
                let l = &LOCKS[k];
                let by: Vec<Vec3> = p.iter().enumerate().map(|(i, p)| outside(*p, l.wide * wide * full(i as f32 / (ALONG - 1) as f32) * 0.8 / LONG)).collect();
                let back = p[ALONG * 2 / 3].z < MIDDLE.z + 0.25;
                for (i, p) in p.iter_mut().enumerate().skip(1) {
                    let near = i.saturating_sub(3)..(i + 4).min(ALONG);
                    let by = near.clone().map(|j| by[j]).sum::<Vec3>() / near.len() as f32 * v;
                    *p = moved_in(*p, by, back);
                }
            }
            None => {}
        }
        if let Some(d) = on_side {
            let to = as_shaped(&d.line.iter().map(|p| from_picture(on_shell(*p))).collect::<Vec<_>>(), k, 0.0, shape);
            if p.is_empty() { p = to } else { p.iter_mut().zip(to).for_each(|(p, to)| *p = p.lerp(to, full_sides)) }
        }
        if p.is_empty() {
            // The front's own, when only the sides are full: nowhere, in the head.
            p = vec![MIDDLE; ALONG];
        }
        let first = m.at.len();
        for i in 0..ALONG {
            let t = i as f32 / (ALONG - 1) as f32;
            let along = (p[(i + 1).min(ALONG - 1)] - p[i.saturating_sub(1)]).normalize_or(Vec3::NEG_Y);
            let mut o = out(p[i]);
            let (mut w, mut h) = old.map_or((0.0, 0.0), |l| (l.wide * wide * full(t), l.thick * full(t).powf(0.8) * (1.0 + 0.1 * shape.apart)));
            let (mut roll, mut lean) = (0.0, 0.34);
            if let Some(d) = new {
                o = o.lerp(faces(p[i]), v).normalize_or(o);
                let to = (d.wide * LONG * (1.32 - 0.58 * shape.apart), d.thick * LONG);
                (w, h) = (w + (to.0 * drawn_full(t) - w) * v, h + (to.1 * drawn_full(t).powf(0.8) - h) * v);
                let [a, b, c] = d.roll;
                roll = v * if t < 0.5 { a + (b - a) * smooth(0.0, 0.5, t) } else { b + (c - b) * smooth(0.5, 1.0, t) };
                lean *= 1.0 - v;
                if full_sides > 0.0 && HANG.iter().any(|h| h.0 == k) {
                    // Seen from the side too: rounder, and turned to it as they go back.
                    let turned = full_sides * v * 0.55 * smooth(0.55, 0.75, t) * smooth(1.2, 0.8, p[i].z);
                    o = o.lerp(out(p[i]), turned).normalize_or(o);
                    h *= 1.0 + 0.5 * full_sides * v * smooth(0.3, 0.6, t);
                }
            }
            if let Some(d) = on_side {
                let k = full_sides;
                let to = (d.wide * LONG * (1.32 - 0.58 * shape.apart), d.thick * LONG);
                (w, h) = (w + (to.0 * side_full(t) - w) * k, h + (to.1 * side_full(t).powf(0.7) - h) * k);
                lean *= 1.0 - 0.6 * k;
            }
            let side = along.cross(o).normalize_or(Vec3::X);
            let up = side.cross(along);
            let (s, c) = roll.to_radians().sin_cos();
            let (side, up) = if roll == 0.0 { (side, up) } else { (side * c + up * s, up * c - side * s) };
            for j in 0..ROUND {
                let a = j as f32 / ROUND as f32 * std::f32::consts::TAU;
                // Rounder outside than in.
                let (c, s) = (a.cos(), a.sin());
                // Its back edge stands out and its front one goes in, under the lock before it, so
                // that they lie like shingles and never run into each other.
                let mut q = p[i] + side * c * w + up * (s * h * if s > 0.0 { 1.0 } else { 0.55 } - c * w * lean);
                if let Some(d) = skin.push_close(q * 0.1, 0.002, 0.03).filter(|_| i > 1) {
                    q += d * 10.0;
                }
                m.at.push(q);
                if i == ALONG - 1 {
                    // It ends in one point.
                    break;
                }
            }
        }
        for i in 0..ALONG {
            for j in 0..=ROUND {
                m.verts.push(first + i * ROUND + if i == ALONG - 1 { 0 } else { j % ROUND });
                m.uv.push(on_picture(locks, k, i as f32 / (ALONG - 1) as f32, j as f32 / ROUND as f32));
            }
        }
        let first = (k * ALONG * (ROUND + 1)) as u32;
        for i in 0..ALONG as u32 - 1 {
            for j in 0..ROUND as u32 {
                let at = |i: u32, j: u32| first + i * (ROUND as u32 + 1) + j;
                let [a, b, c, d] = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
                m.indices.extend([a, b, d]);
                if i < ALONG as u32 - 2 {
                    m.indices.extend([b, c, d]);
                }
            }
        }
    }
    m
}

/// A lock as [`crate::groom`] builds on it: the places round it from its root to its point, how
/// far along the light lies on it, and whether it lies under the others.
pub(crate) struct Laid {
    pub rings: Vec<[Vec3; ROUND]>,
    pub light: f32,
    pub under: bool,
}

/// What the sliders for every cut do to locks laid by hand, -1 to 1 each and 0 as they were laid.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Touch {
    length: f32,
    volume: f32,
    fringe: f32,
    lift: f32,
    wave: f32,
    ends: f32,
    uneven: f32,
    thick: f32,
    /// Without single hairs over them, as a cartoon's are.
    pub smooth: bool,
}

impl Touch {
    pub fn of(s: &crate::Settings) -> Touch {
        Touch { length: s.of("cut_length"), volume: s.of("cut_volume"), fringe: s.of("cut_fringe"), lift: s.of("cut_lift"), wave: s.of("cut_wave"), ends: s.of("cut_ends"), uneven: s.of("cut_uneven"), thick: s.of("cut_locks"), smooth: s.of("toon_hair") > 0.0 }
    }

    /// Lock `k`, laid as `rings`, with them.
    fn on(&self, k: usize, rings: &mut [[Vec3; ROUND]]) {
        if *self == (Touch { smooth: self.smooth, ..Touch::default() }) {
            return;
        }
        let last = rings.len() - 1;
        let was: Vec<(Vec3, [Vec3; ROUND])> = rings.iter().map(|r| { let c = r.iter().sum::<Vec3>() / ROUND as f32; (c, r.map(|p| p - c)) }).collect();
        let half = |n: usize| was[n].1.iter().map(|p| p.length()).sum::<f32>() / ROUND as f32;
        let of = |s: u32| crate::hairdo::hash(k as u32 + 900, s);
        // How far it is one of those that come down over the face.
        let end = was[last].0;
        let face = smooth(0.3, 0.9, was[last * 3 / 5].0.z - MIDDLE.z);
        let long = (1.0 + 0.4 * self.length + 0.3 * self.fringe * face + 0.35 * self.uneven * (of(1) - 0.5)).max(0.35);
        let tip = (end - was[last.saturating_sub(3)].0).normalize_or(Vec3::NEG_Y);
        let way = (tip + Vec3::NEG_Y).normalize_or(Vec3::NEG_Y);
        let all: f32 = was.windows(2).map(|w| w[0].0.distance(w[1].0)).sum();
        for (n, ring) in rings.iter_mut().enumerate() {
            let t = n as f32 / last as f32;
            // Where that far along it was; past its end it hangs on down.
            let to = (t * long * last as f32).min(last as f32);
            let i = (to as usize).min(last - 1);
            let f = to - i as f32;
            let mut c = was[i].0.lerp(was[i + 1].0, f) + way * all * (t * long - 1.0).max(0.0);
            // As thick as it was at that part of its own length, to its point.
            let thin = half(n) / (half(i) + (half(i + 1) - half(i)) * f).max(1e-3);
            let o = crate::grown::out(c);
            let hangs = smooth(0.0, 0.35, t);
            let top = smooth(0.5, 1.2, c.y - MIDDLE.y);
            c += o * hangs * (if self.volume > 0.0 { 0.3 } else { 0.12 }) * self.volume;
            c += Vec3::Y * hangs * top * self.lift * if self.lift > 0.0 { 0.35 } else { 0.1 };
            let a = t * long * 11.0 + of(2) * std::f32::consts::TAU;
            let side = Vec3::Y.cross(o).normalize_or(Vec3::X);
            c += (side * a.sin() + o * 0.5 * (a.cos() + 0.4)) * self.wave * 0.12 * smooth(0.2, 0.7, t);
            let flick = smooth(0.65, 1.0, t).powi(2);
            c += (o + Vec3::Y * 0.7 * f32::from(self.ends > 0.0)) * self.ends * 0.35 * flick;
            // No further into the head than it was laid.
            let skull = crate::hairdo::Skull::get();
            let least = skull.off(was[i].0.lerp(was[i + 1].0, f)).min(half(n));
            c += o * (least - skull.off(c)).max(0.0);
            let wide = thin * (1.0 + 0.3 * self.thick) * (1.0 + 0.15 * self.volume);
            *ring = std::array::from_fn(|j| c + was[i].1[j].lerp(was[i + 1].1[j], f) * wide);
        }
    }
}

/// All of them, where `shape` has them and as `touch` has them there.
pub(crate) fn laid(shape: &Shape, touch: &Touch) -> Vec<Laid> {
    let shape = Shape { mirror: false, apart: shape.apart.max(0.05), ..*shape };
    let at = crate::hairdo::places(shape);
    let each = (ALONG - 1) * ROUND + 1;
    at.chunks(each).enumerate().filter(|(_, p)| p[0].distance(p[each - 1]) > 0.1).map(|(k, p)| {
        let mut rings: Vec<[Vec3; ROUND]> = (0..ALONG).map(|i| std::array::from_fn(|j| p[(i * ROUND + j).min(each - 1)])).collect();
        touch.on(k, &mut rings);
        let light = SIDES.iter().find(|d| d.was == k && shape.sides > 0.0).map(|d| d.light).or_else(|| DRAWN.iter().find(|d| d.was == k && shape.variety > 0.0).map(|d| d.light)).unwrap_or(0.42 + 0.2 * (k as f32 * 0.618).fract());
        let under = if shape.sides > 0.0 { SIDES.iter().any(|d| d.under && d.was == k) || k == 16 || k == 17 } else { (16..LOCKS.len()).contains(&k) };
        Laid { rings, light, under }
    }).collect()
}

/// How far round the head (degrees to their left) the lock each of these places is on comes down.
pub(crate) fn comes(at: &[Vec3]) -> Vec<f32> {
    at.chunks((ALONG - 1) * ROUND + 1).flat_map(|p| {
        let end = p.iter().fold(p[0], |a, b| if b.y < a.y { *b } else { a }) - MIDDLE;
        std::iter::repeat_n(end.x.atan2(end.z).to_degrees(), p.len())
    }).collect()
}

/// How many pixels the picture is wide and high, and those about the edge of each lock's part of
/// it that the next one's don't show through when it is seen small.
const N: usize = 1024;
const GAP: f32 = 3.0;
/// How many locks lie end to end across it, and how many rows of them there are: about as many
/// pixels to a length round a lock as along it.
const ACROSS: usize = 3;
/// The size of a lock's part of it, when there are `locks`.
fn part(locks: usize) -> [f32; 2] {
    [N as f32 / ACROSS as f32, N as f32 / locks.max(ALL).div_ceil(ACROSS) as f32]
}

/// Where on the picture a place on lock `k` is: along it, then round it.
fn on_picture(locks: usize, k: usize, t: f32, round: f32) -> Vec2 {
    let part = part(locks);
    let at = |i: usize, part: f32, t: f32| (i as f32 * part + GAP + t * (part - 2.0 * GAP)) / N as f32;
    Vec2::new(at(k % ACROSS, part[0], t), at(k / ACROSS, part[1], round))
}

/// Which lock a pixel is on, how far along it and round it.
fn lock_at(x: usize, y: usize, locks: usize) -> (usize, f32, f32) {
    let size = part(locks);
    let of = |x: usize, part: f32| {
        let i = ((x as f32 + 0.5) / part) as usize;
        (i, ((x as f32 + 0.5 - i as f32 * part - GAP) / (part - 2.0 * GAP)).clamp(0.0, 1.0))
    };
    let ((i, t), (j, round)) = (of(x, size[0]), of(y, size[1]));
    ((j * ACROSS + i).min(locks - 1), t, round)
}

/// How open to the light each drawn corner is, 0 to 1: less where other locks lie over it or
/// close beside it. Worked out once, for them as they usually lie: it hardly changes with
/// the sliders, and their picture needn't be drawn again for each.
fn open(shape: &Shape) -> Vec<f32> {
    let m = made(shape);
    const NEAR: f32 = 0.3;
    let mut lock = vec![0; m.at.len()];
    let mut n = vec![Vec3::ZERO; m.at.len()];
    m.verts.iter().enumerate().for_each(|(i, v)| lock[*v] = i / (ALONG * (ROUND + 1)));
    for t in m.indices.as_chunks::<3>().0 {
        let [a, b, c] = t.map(|i| m.verts[i as usize]);
        let x = (m.at[b] - m.at[a]).cross(m.at[c] - m.at[a]);
        [a, b, c].iter().for_each(|v| n[*v] += x);
    }
    let each = |i: usize| {
        let (p, n) = (m.at[i], n[i].normalize_or_zero());
        let over: f32 = m.at.iter().zip(&lock).filter(|q| *q.1 != lock[i]).map(|(q, _)| {
            let d = *q - p;
            let far = d.length();
            if far >= NEAR || far < 1e-4 { 0.0 } else { (d.dot(n) / far + 0.15).max(0.0) * (1.0 - far / NEAR) }
        }).sum();
        1.0 / (1.0 + over * 0.16)
    };
    let all: Vec<usize> = (0..m.at.len()).collect();
    let open: Vec<f32> = std::thread::scope(|s| {
        let parts: Vec<_> = all.chunks(all.len().div_ceil(8)).map(|c| s.spawn(|| c.iter().map(|i| each(*i)).collect::<Vec<_>>())).collect();
        parts.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    let of: Vec<f32> = m.verts.iter().map(|v| open[*v]).collect();
    crate::paint::spread(&m.uv, &m.indices, &of, N)
}

/// Their picture, how light: darker at the roots, along the edges, and where a lock faces the
/// head, so that each reads against the next.
pub(crate) fn picture(shape: &Shape) -> image::RgbaImage {
    static OPEN: [OnceLock<Vec<f32>>; 3] = [const { OnceLock::new() }; 3];
    let (variety, locks) = (shape.variety, count(shape));
    if shape.sides > 0.0 {
        let open = OPEN[2].get_or_init(|| open(&Shape { sides: 1.0, ..AS_DRAWN }));
        return drawn(locks, |i| open[i]);
    }
    let first = OPEN[0].get_or_init(|| open(&Shape { apart: 0.5, sweep: 0.5, ..Shape::default() }));
    let varied = (variety > 0.0).then(|| OPEN[1].get_or_init(|| open(&AS_DRAWN)));
    let open = |i: usize| varied.map_or(first[i], |to| first[i] + (to[i] - first[i]) * variety);
    drawn(locks, open)
}

fn drawn(locks: usize, open: impl Fn(usize) -> f32) -> image::RgbaImage {
    let lightest = 255.0 / crate::wear::LIGHTEST;
    let behind = |k: usize| if locks == MOST { SIDES.iter().any(|d| d.under && d.was == k) || k == 16 || k == 17 } else { (16..LOCKS.len()).contains(&k) };
    image::RgbaImage::from_fn(N as u32, N as u32, |x, y| {
        let (k, t, round) = lock_at(x as usize, y as usize, locks);
        let up = (round * std::f32::consts::TAU).sin();
        let mut l = 0.42 + 0.66 * smooth(-0.15, 0.8, up);
        l *= 0.62 + 0.38 * smooth(0.0, 0.16, t);
        l *= 0.86 + 0.14 * smooth(1.0, 0.8, t);
        if behind(k) {
            l *= 0.6;
        }
        l *= 0.12 + 1.0 * open((y as usize) * N + x as usize).clamp(0.0, 1.0);
        let l = (l * lightest).min(255.0) as u8;
        image::Rgba([l, l, l, 255])
    })
}

/// For each pixel of that picture, where it is across the strands and along them.
pub(crate) fn strands(shape: &Shape) -> Vec<(f32, f32)> {
    let locks = count(shape);
    (0..N * N).map(|i| {
        let (k, t, round) = lock_at(i % N, i / N, locks);
        // Drawn together to the point, as the lock is.
        ((round - 0.25) * 9.0 + k as f32 * 37.3, t * 3.0 + k as f32 * 1.7)
    }).collect()
}

/// How light each pixel of that picture is with a varied front, by `much`: each lock with one
/// broad soft light where it bends most, darker to its root and its end, and a few thin
/// broken lines.
pub(crate) fn shine(much: f32, shape: &Shape) -> Vec<f32> {
    static BENDS: [OnceLock<Vec<f32>>; 2] = [const { OnceLock::new() }; 2];
    let (locks, sides) = (count(shape), shape.sides > 0.0);
    let bends = BENDS[sides as usize].get_or_init(|| (0..if sides { MOST } else { ALL }).map(|k| {
        if let Some(d) = SIDES.iter().find(|d| d.was == k && sides) {
            return d.light;
        }
        if let Some(d) = DRAWN.iter().find(|d| d.was == k) {
            return d.light;
        }
        let p = line(&LOCKS[k], &AS_DRAWN);
        let t = |i: usize| i as f32 / (ALONG - 1) as f32;
        let turn = |i: usize| (p[i + 3] - p[i]).normalize_or_zero().distance((p[i] - p[i - 3]).normalize_or_zero()) * (0.35 + out(p[i]).y.max(0.0));
        let all = ALONG / 4..ALONG * 5 / 8;
        let sum: f32 = all.clone().map(|i| turn(i).powi(3)).sum();
        // Between where it bends, by how much.
        all.map(|i| t(i) * turn(i).powi(3)).sum::<f32>() / sum.max(1e-6)
    }).collect());
    let rand = |k: usize, n: u32| crate::hairdo::hash(k as u32 * 31 + n, 77);
    let bell = |x: f32| (-x * x).exp();
    (0..N * N).map(|i| {
        let (k, t, round) = lock_at(i % N, i / N, locks.max(ALL));
        let across = round - 0.25 - if round > 0.75 { 1.0 } else { 0.0 };
        // It isn't straight over the lock, but further along on some strands.
        let at = bends[k] + 0.035 * (across * 23.0 + k as f32).sin() + 0.02 * (across * 61.0 + k as f32 * 2.0).sin();
        let light = 1.7 * bell((t - at) / 0.12) * bell((across - 0.02) / 0.15);
        let dark = 0.5 * smooth(0.24, 0.0, t) + 0.45 * smooth(0.78, 1.0, t);
        let lines: f32 = (0..4).map(|n| {
            let c = (rand(k, n) - 0.5) * 0.46 + 0.025 * (t * 7.0 + rand(k, n + 8) * 6.0).sin();
            let (from, long) = (0.08 + 0.6 * rand(k, n + 16), 0.12 + 0.16 * rand(k, n + 24));
            let there = smooth(from, from + 0.04, t) * smooth(from + long, from + long - 0.05, t) * smooth(0.0, 0.02, (t - from - long * 0.55).abs() - 0.008);
            bell((across - c) / 0.013) * there * if n % 2 == 0 { 0.8 } else { -0.6 }
        }).sum();
        (1.0 + much * (light - dark + lines)).max(0.05)
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where lock `k`'s end is in the picture the varied front was drawn from.
    fn end(m: &Made, k: usize) -> [f32; 2] {
        on_drawing(m.at[k * ((ALONG - 1) * ROUND + 1) + (ALONG - 1) * ROUND])
    }

    /// With all the variety there is, each end of the front is where it was drawn, and what
    /// lies behind leaves the gaps between them and the notch in the outline free.
    #[test]
    fn a_varied_front_ends_where_it_was_drawn() {
        let m = made(&AS_DRAWN);
        for (k, to) in [(0, [0.57, 0.1]), (8, [0.83, -1.45]), (9, [1.2, -1.3]), (2, [1.6, -0.9]), (14, [1.85, -0.25])] {
            let at = end(&m, k);
            assert!((at[0] - to[0]).hypot(at[1] - to[1]) < 0.15, "lock {k} ends at {at:?}, not {to:?}");
        }
        let places: Vec<[f32; 2]> = m.at.iter().map(|p| on_drawing(*p)).collect();
        // Nothing in the gap to the outer flick, nor over the notch.
        let there = |x: [f32; 2], y: [f32; 2]| places.iter().filter(|p| (x[0]..x[1]).contains(&p[0]) && (y[0]..y[1]).contains(&p[1])).count();
        assert_eq!((there([1.72, 1.86], [0.1, 0.2]), there([0.98, 1.3], [1.95, 3.0])), (0, 0));
        let top = places.iter().max_by(|a, b| a[1].total_cmp(&b[1])).unwrap();
        assert!(top[0].abs() < 0.3 && (2.2..2.6).contains(&top[1]), "{top:?}");
    }

    /// With none it is what it was before there was any, and a little moves it only a little.
    #[test]
    fn a_varied_front_grows_from_the_one_before() {
        let with = |variety: f32| made(&Shape { apart: 0.5, variety, ..Shape::default() });
        let (was, little) = (with(0.0), with(0.001));
        assert_eq!(was.at.len(), LOCKS.len() * ((ALONG - 1) * ROUND + 1));
        assert_eq!(little.at.len(), ALL * ((ALONG - 1) * ROUND + 1));
        assert!(was.at.iter().zip(&little.at).all(|(a, b)| a.distance(*b) < 0.02));
    }

    /// Full sides cover the left of the head, and grow from what was there without them.
    #[test]
    fn full_sides_cover_the_left() {
        let with = |sides: f32| made(&Shape { sides, ..AS_DRAWN });
        let (was, little, m) = (with(0.0), with(0.001), with(1.0));
        assert_eq!((was.at.len(), m.at.len()), (ALL * ((ALONG - 1) * ROUND + 1), MOST * ((ALONG - 1) * ROUND + 1)));
        assert!(was.at.iter().zip(&little.at).all(|(a, b)| a.distance(*b) < 0.02));
        // Seen from their left, over the temple, the ear and the jaw: how much has hair over it.
        let bare = |m: &Made| {
            let tris: Vec<[Vec2; 3]> = m.indices.as_chunks::<3>().0.iter().map(|t| t.map(|i| m.at[m.verts[i as usize]])).filter(|t| t.iter().all(|p| p.x > 0.3)).map(|t| t.map(|p| Vec2::new(p.z, p.y))).collect();
            let side = |a: Vec2, b: Vec2, p: Vec2| (b - a).perp_dot(p - a);
            let covers = |t: &[Vec2; 3], p: Vec2| { let s = [side(t[0], t[1], p), side(t[1], t[2], p), side(t[2], t[0], p)]; s.iter().all(|x| *x >= 0.0) || s.iter().all(|x| *x <= 0.0) };
            (0..400).map(|i| Vec2::new(0.1 + 0.05 * (i % 20) as f32, 6.8 + 0.06 * (i / 20) as f32)).filter(|p| !tris.iter().any(|t| covers(t, *p))).count()
        };
        assert!(bare(&m) == 0 && bare(&was) > 8, "{} bare, {} before", bare(&m), bare(&was));
    }
}
