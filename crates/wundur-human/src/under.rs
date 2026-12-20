//! The layer under the clothes: a top and a bottom, each from small to full, painted on the skin
//! so that nothing can pass through it. Its edges are worked out on the usual body, so they follow
//! any shape.

use wundur_render::glam::{Vec2, Vec3};
use wundur_render::gltf::Texture;

use crate::body::usual;
use crate::data::Body;
use crate::doc::{Color, Cut};

/// How one is cut, and its colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layer {
    /// From -1, small, to 1, full.
    pub size: f32,
    /// How far down a top goes, or how far up a bottom: -1 to 1.
    pub long: f32,
    pub color: Color,
}

/// Plain charcoal.
pub const USUAL: Color = Color([52, 52, 54]);

impl Layer {
    /// What a [`Cut`] makes of the top (0) or the bottom (1).
    pub fn of(half: usize, cut: &Cut, color: Option<Color>) -> Layer {
        Layer { size: cut.size, long: if half == 0 { cut.length } else { cut.rise }, color: color.unwrap_or(USUAL) }
    }

    /// The same shape, whatever its colour.
    pub fn same_shape(a: &[Option<Layer>; 2], b: &[Option<Layer>; 2]) -> bool {
        let shape = |u: &Option<Layer>| u.map(|u| (u.size, u.long));
        shape(&a[0]) == shape(&b[0]) && shape(&a[1]) == shape(&b[1])
    }
}

// On the usual body ([`usual`]), in decimetres.
const CHEST: f32 = 3.84;
const CROTCH: f32 = -0.42;
const ANKLE: f32 = -6.9;
/// The middle of a strap over the shoulder.
const STRAP: f32 = 1.0;
/// Over the shoulders, under the chin.
const THROAT: f32 = 5.75;

fn mix(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}

/// From `a` at -1 over `b` at 0 to `c` at 1.
fn over(a: f32, b: f32, c: f32, k: f32) -> f32 {
    if k < 0.0 { mix(b, a, -k) } else { mix(b, c, k) }
}

/// The larger, rounded where they meet.
fn either(a: f32, b: f32, round: f32) -> f32 {
    let h = (round - (a - b).abs()).max(0.0) / round;
    a.max(b) + h * h * round * 0.25
}

/// The size of what fills a gap in clothes: small, and without straps, which would show.
const GAP: f32 = -2.0;

/// How far inside the top a place is (negative: outside).
fn top(p: Vec3, size: f32, long: f32) -> f32 {
    let q = p.x.abs();
    let k = ((size + 1.0) / 2.0).max(0.0);
    let back = ((0.5 - p.z) / 0.6).clamp(0.0, 1.0);
    let hem = p.y - over(CHEST - 0.72, 2.2, 0.55, long);
    // The neckline dips between the straps, less at the back.
    let neck = mix(4.28, 4.8, k) + 0.3 * k * back + mix(0.12, 0.4, k) * (q / STRAP).min(1.0).powi(2);
    let wide = mix(0.11, 0.36, k);
    // In from the side under the arm to the strap's outer edge.
    let side = if p.y < 3.8 {
        mix(2.0, 1.56, ((p.y - 3.0) / 0.8).clamp(0.0, 1.0))
    } else {
        let t = ((p.y - 3.8) / 1.0).min(1.0);
        mix(1.56, STRAP + wide, t * (2.0 - t))
    } - q;
    let strap = (q - STRAP + wide).min(p.y - CHEST).min(THROAT - p.y);
    let upper = if size == GAP { neck - 0.06 - p.y } else { either(neck - p.y, strap, 0.35) };
    upper.min(side).min(hem)
}

/// How far inside the bottom a place is.
fn bottom(p: Vec3, size: f32, long: f32) -> f32 {
    let (q, size) = (p.x.abs(), size.max(-1.0));
    let back = ((0.3 - p.z) / 0.6).clamp(0.0, 1.0);
    let waist = over(0.55, 1.0, 2.2, long) + 0.3 * back - p.y;
    let leg = p.y - (over(CROTCH - 0.16, CROTCH - 0.95, ANKLE, size) + over(0.36, 0.06, 0.0, size) * q);
    waist.min(leg).min(3.2 - q)
}

/// The places nobody is seen without something on, above and below.
pub fn core() -> &'static [Vec<usize>; 2] {
    static CORE: std::sync::OnceLock<[Vec<usize>; 2]> = std::sync::OnceLock::new();
    CORE.get_or_init(|| {
        let body = Body::get();
        let skin = &body.parts[0];
        let mut on = vec![false; body.base.len()];
        body.indices[skin.start..skin.start + skin.len].iter().for_each(|i| on[body.verts[*i as usize] as usize] = true);
        let of = |there: fn(Vec3) -> bool| (0..on.len()).filter(|v| on[*v] && there(usual()[*v])).collect();
        [of(|p| p.z > 0.5 && (p.x.abs() - 0.99).abs() < 0.3 && (p.y - CHEST).abs() < 0.3), of(|p| p.x.abs() < 1.2 && p.y < CROTCH + 0.9 && p.y > CROTCH - 0.1)]
    })
}

/// What is drawn when there has to be something: as much as usual on a bare body, and the least
/// under clothes that leave a gap.
pub fn cover(half: usize, bare: bool) -> Layer {
    let cut = Cut::usual(["base_under_top", "base_under_bottom"][half]).unwrap_or_default();
    if bare { Layer::of(half, &cut, None) } else { Layer { size: GAP, long: -1.0, color: USUAL } }
}

/// How far inside each of the two a texel is, at every size: in red the top, in green the
/// bottom, in thousandths of a decimetre from 20 outside it.
pub fn depths(under: &[Option<Layer>; 2], n: usize) -> Vec<(u32, u32, Vec<u8>)> {
    let body = Body::get();
    let skin = &body.parts[0];
    let shape = usual();
    let mut px = vec![0u8; n * n * 4];
    // Past an edge of the picture's pieces, for its smaller sizes.
    const PAST: f32 = 4.0;
    let mut own = vec![false; n * n];
    for t in body.indices[skin.start..skin.start + skin.len].as_chunks::<3>().0 {
        let p = t.map(|i| shape[body.verts[i as usize] as usize]);
        let at = |p: Vec3| -> [f32; 2] { [under[0].map_or(-1.0, |u| top(p, u.size, u.long)), under[1].map_or(-1.0, |u| bottom(p, u.size, u.long))] };
        // No triangle is as long as this.
        if p.iter().all(|p| at(*p).iter().all(|d| *d < -0.9)) {
            continue;
        }
        let uv = t.map(|i| body.uv[i as usize] * n as f32);
        let area = (uv[1] - uv[0]).perp_dot(uv[2] - uv[0]);
        if area.abs() < 1e-6 {
            continue;
        }
        let long = [0, 1, 2].map(|k| (uv[(k + 1) % 3] - uv[(k + 2) % 3]).length().max(1e-3));
        let (lo, hi) = (uv[0].min(uv[1]).min(uv[2]) - PAST, uv[0].max(uv[1]).max(uv[2]) + PAST);
        for y in lo.y.max(0.0) as usize..=(hi.y as usize).min(n - 1) {
            for x in lo.x.max(0.0) as usize..=(hi.x as usize).min(n - 1) {
                let q = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                let w = [0, 1, 2].map(|k| (uv[(k + 1) % 3] - q).perp_dot(uv[(k + 2) % 3] - q) / area);
                let past = (0..3).map(|k| -w[k] * area.abs() / long[k]).fold(0.0, f32::max);
                let i = y * n + x;
                if past <= 0.0 || (past < PAST && !own[i]) {
                    own[i] = past <= 0.0;
                    let d = at(p[0] * w[0] + p[1] * w[1] + p[2] * w[2]).map(|d| ((d + 0.02) * 1000.0).clamp(0.0, 255.0) as u8);
                    px[i * 4..i * 4 + 4].copy_from_slice(&[d[0], d[1], 0, 255]);
                }
            }
        }
    }
    Texture::new(image::RgbaImage::from_raw(n as u32, n as u32, px).unwrap()).levels
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::body::Human;
    use crate::doc::{CharacterDoc, Settings};
    use crate::wear::items;

    fn worn(wear: &str) -> [Option<Layer>; 2] {
        let d = CharacterDoc::parse(&format!(r#"{{"format":"wundur-character","version":1,"wear":{wear}}}"#)).unwrap();
        let mut h = Human::new(Settings::default());
        h.dress(&d.wear);
        h.under()
    }

    #[test]
    fn a_bare_half_is_covered_and_nothing_is_drawn_under_clothes() {
        let usual = [0, 1].map(|half| Some(cover(half, true)));
        assert_eq!(worn("{}"), usual);
        assert_eq!(worn(r#"{"top":{"id":"base_top"}}"#), [None, usual[1]]);
        assert_eq!(worn(r#"{"bottom":{"id":"base_bottom"}}"#), [usual[0], None]);
        for fit in [-1, 0, 1] {
            for neck in ["crew", "scoop", "v", "high"] {
                for long in [-1, 0, 1] {
                    let wear = format!(r#"{{"top":{{"id":"base_top","fit":{fit},"neck":"{neck}","length":{long},"sleeve":{long}}},"bottom":{{"id":"base_bottom","fit":{fit},"length":{long},"rise":{long}}}}}"#);
                    // The shortest can be looked into: those are kept on the safe side.
                    for (half, u) in worn(&wear).into_iter().enumerate() {
                        assert!(u.is_none() || long == -1 && u == Some(cover(half, false)), "{wear}");
                    }
                }
            }
        }
        // Something chosen is there, whatever goes over it; what isn't known is no cover.
        let some = worn(r##"{"under_top":{"id":"base_under_top","size":1,"color":"#ffffff"},"top":{"id":"base_top"},"under_bottom":{"id":"gone"}}"##);
        assert_eq!(some, [Some(Layer { size: 1.0, long: -0.75, color: Color([255; 3]) }), usual[1]]);
        assert_eq!(worn(r#"{"top":{"id":"gone"}}"#), usual);
    }

    /// Every size covers what is always covered, and more of it is never less.
    #[test]
    fn every_size_covers_and_the_head_hands_and_feet_stay_clear() {
        let steps = [-1.0, -0.5, 0.0, 0.5, 1.0];
        assert!(core()[0].iter().all(|v| top(usual()[*v], GAP, -1.0) > 0.0));
        let body = Body::get();
        let skin = &body.parts[0];
        let on: std::collections::BTreeSet<usize> = body.indices[skin.start..skin.start + skin.len].iter().map(|i| body.verts[*i as usize] as usize).collect();
        for (half, f) in [(0, top as fn(Vec3, f32, f32) -> f32), (1, bottom)] {
            for long in steps {
                let mut before = 0;
                for size in steps {
                    let inside: Vec<usize> = on.iter().copied().filter(|v| f(usual()[*v], size, long) > 0.0).collect();
                    assert!(inside.len() > before, "{half} {size} {long}");
                    before = inside.len();
                    assert!(inside.iter().all(|v| usual()[*v].y < 5.75 && usual()[*v].y > -7.1 && usual()[*v].x.abs() < 3.0));
                    if half == 0 {
                        assert!(core()[0].iter().all(|v| f(usual()[*v], size, long) > 0.0), "{size} {long}");
                    }
                }
            }
        }
        assert!(core().iter().all(|c| c.len() > 40));
    }

    #[test]
    #[ignore = "a list to read: what leaves a gap, and gets the least cover under it"]
    fn gaps() {
        for i in items().iter().filter(|i| ["top", "bottom", "whole"].contains(&i.slot.as_str())) {
            let u = worn(&format!(r#"{{"{}":{{"id":"{}"}}}}"#, i.slot, i.id));
            println!("{} {}: {:?}", i.slot, i.id, u.map(|u| u.map(|u| u.size)));
        }
    }
}
