//! The small pictures of types and styles in the builder's simple view: run it again when one of
//! them changes, from the repository's root:
//! `cargo run --release -p wundur-human --example tiles -- crates/wundur-app/assets/character`

use wundur_human::kinds::{KINDS, Recipe, STYLES, style};
use wundur_human::{CharacterDoc, Color, Human};
use wundur_render::view::{FrameRenderer, FrameSpec, Orbit};
use wundur_render::{Look, Rig, glam::Vec3, gpu::GpuRenderer};

const SIZE: u32 = 144;

fn main() {
    let dir = std::path::PathBuf::from(std::env::args().nth(1).expect("a folder to write to"));
    let someone = |man: bool, hair: &str, color: [u8; 3]| {
        let mut d = CharacterDoc::default();
        d.settings = d.settings.with("masculine", man as u8 as f32).with("age", 28.0).with("caucasian", 0.6).with("african", 0.25).with("asian", 0.15).with("mouth_corners", 0.3);
        d.wear = d.wear.with("top", "base_top").with("bottom", "base_bottom");
        d.wear.put("hair", (!hair.is_empty()).then_some(hair));
        d.wear.paint("hair", Some(Color(color)));
        d.wear.paint("brows", Some(Color(color)));
        d.wear.paint("top", Some(Color([52, 96, 104])));
        d
    };
    let mut r = GpuRenderer::default();
    let mut shoot = |name: &str, d: &CharacterDoc, near: f32| {
        let mut h = Human::new(d.settings);
        h.dress(&d.wear);
        h.paint();
        let e = h.pupils();
        let o = Orbit { yaw: 22.0, pitch: 2.0, distance: near, target: Vec3::new(0.0, (e[0].y + e[1].y) * 0.5 - 0.02, (e[0].z + e[1].z) * 0.5 - 0.08) };
        let look = Look { light: Rig::Studio, ..Default::default() };
        let big = r.render(&h.model, &h.pose(None), &o.camera(), &FrameSpec { width: SIZE * 4, height: SIZE * 4, look, best: true });
        let small = image::imageops::resize(&big, SIZE, SIZE, image::imageops::FilterType::Lanczos3);
        image::DynamicImage::ImageRgba8(small).to_rgb8().save(dir.join(format!("{name}.png"))).unwrap();
    };
    for k in &KINDS {
        let who = match k.id {
            "orc" => someone(true, "", [30, 26, 22]),
            "demon" => someone(true, "base_crop", [26, 22, 22]),
            "undead" => someone(true, "base_side_part", [52, 46, 40]),
            "elf" => someone(false, "long01", [214, 184, 128]),
            _ => someone(false, "base_bob", [92, 56, 36]),
        };
        shoot(&format!("type-{}", k.id), &who.typed(&Recipe::of(k), 1.0).styled(style("painted").unwrap()), if k.id == "demon" { 0.95 } else { 0.72 });
    }
    for s in &STYLES {
        shoot(&format!("style-{}", s.id), &someone(false, "base_bob", [92, 56, 36]).styled(s), if matches!(s.id, "film" | "saturday") { 1.02 } else { 0.6 });
    }
}
