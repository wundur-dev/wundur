//! Reading the packed body (`data/body.bin`, made by `examples/pack.rs`).
//!
//! zlib over: a JSON header (u32 length first), the positions (3 f32 each, decimetres), each
//! position's four bones (u8) and weights (f32), the drawn vertices' positions (u16) and UVs,
//! the triangles (u32), then the targets' rows as byte planes: index gaps (u16) and x, y, z
//! (i16, tenths of a millimetre).

use std::collections::HashMap;
use std::io::Read;
use std::sync::OnceLock;

use serde::Deserialize;
use wundur_render::glam::{Vec2, Vec3, Vec4};

#[derive(Deserialize)]
struct Header {
    positions: usize,
    verts: usize,
    indices: usize,
    rows: usize,
    parts: Vec<Part>,
    joints: Vec<Joint>,
    suit: Vec<usize>,
    flat: Vec<usize>,
    targets: Vec<Span>,
}

#[derive(Deserialize)]
struct Span {
    name: String,
    start: usize,
    len: usize,
}

/// A run of triangles drawn with one material: `skin` (with the suit painted on) or `eyes`.
#[derive(Deserialize)]
pub struct Part {
    pub name: String,
    pub start: usize,
    pub len: usize,
}

/// A bone: its ends are the middles of some of the mesh's positions, so it follows the shape.
#[derive(Deserialize)]
pub struct Joint {
    pub name: String,
    pub parent: Option<usize>,
    pub head: Vec<usize>,
    pub tail: Vec<usize>,
}

/// Where a target moves which positions, at full strength.
pub type Target = Vec<(u16, [i16; 3])>;

/// Targets' units in the mesh's (decimetres).
pub const TARGET_UNIT: f32 = 0.001;

pub struct Body {
    pub base: Vec<Vec3>,
    pub bones: Vec<[u16; 4]>,
    pub weights: Vec<Vec4>,
    /// Each drawn vertex's position.
    pub verts: Vec<u16>,
    pub uv: Vec<Vec2>,
    pub indices: Vec<u32>,
    pub parts: Vec<Part>,
    pub joints: Vec<Joint>,
    /// Positions under the suit, away from its edge.
    pub suit: Vec<usize>,
    /// Those of them where cloth would lie flat over a small shape.
    pub flat: Vec<usize>,
    pub targets: HashMap<String, Target>,
}

static BODY: &[u8] = include_bytes!("../data/body.bin");
pub(crate) static SKIN: &[u8] = include_bytes!("../data/skin.jpg");

impl Body {
    /// The body, read once for the whole app.
    pub fn get() -> &'static Body {
        static READ: OnceLock<Body> = OnceLock::new();
        READ.get_or_init(Body::read)
    }

    fn read() -> Body {
        let mut raw = vec![];
        flate2::read::ZlibDecoder::new(BODY).read_to_end(&mut raw).expect("the packed body is whole");
        let mut at = 0;
        let mut take = |n: usize| {
            at += n;
            &raw[at - n..at]
        };
        let len = u32::from_le_bytes(take(4).try_into().unwrap()) as usize;
        let h: Header = serde_json::from_slice(take(len)).expect("the packed body's header");
        let floats = |b: &[u8]| -> Vec<f32> { b.as_chunks::<4>().0.iter().map(|c| f32::from_le_bytes(*c)).collect() };
        let base = floats(take(h.positions * 12)).as_chunks::<3>().0.iter().map(|p| Vec3::from_array(*p)).collect();
        let (mut bones, mut weights) = (vec![], vec![]);
        for _ in 0..h.positions {
            let b = take(4);
            bones.push([b[0] as u16, b[1] as u16, b[2] as u16, b[3] as u16]);
            weights.push(Vec4::from_slice(&floats(take(16))));
        }
        let verts = take(h.verts * 2).as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
        let uv = floats(take(h.verts * 8)).as_chunks::<2>().0.iter().map(|p| Vec2::from_array(*p)).collect();
        let indices = take(h.indices * 4).as_chunks::<4>().0.iter().map(|c| u32::from_le_bytes(*c)).collect();
        let mut plane = || -> Vec<[u8; 2]> {
            let (low, high) = take(h.rows * 2).split_at(h.rows);
            low.iter().zip(high).map(|(a, b)| [*a, *b]).collect()
        };
        let gaps = plane();
        let d = [plane(), plane(), plane()];
        let targets = h
            .targets
            .into_iter()
            .map(|t| {
                let mut i = 0;
                let rows = (t.start..t.start + t.len)
                    .map(|r| {
                        i += u16::from_le_bytes(gaps[r]);
                        (i, [0, 1, 2].map(|k| i16::from_le_bytes(d[k][r])))
                    })
                    .collect();
                (t.name, rows)
            })
            .collect();
        Body { base, bones, weights, verts, uv, indices, parts: h.parts, joints: h.joints, suit: h.suit, flat: h.flat, targets }
    }

    pub fn joint(&self, name: &str) -> Option<usize> {
        self.joints.iter().position(|j| j.name == name)
    }
}
