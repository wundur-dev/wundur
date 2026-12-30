//! A parametric human, for Wundur's character builder: one fixed mesh whose shape is blended
//! from targets, with its joints, its clothes, and animations from other skeletons played on it.
//!
//! - [`data`]: the packed body (MakeHuman's CC0 mesh, targets, joints and weights).
//! - [`doc`]: the `.character.json` file: the settings, and their limits.
//! - [`body`]: a [`Human`](body::Human): the settings turned into a model to draw.
//! - [`wear`]: hair, brows, lashes and clothes, refitted to the shape, and who made them.
//! - [`contact`]: hands and feet put right for this body: out of it, and on what they touch.
//! - [`aged`], [`creases`]: what years do to a face, and every wrinkle on it.
//! - [`face`]: every shape a face has, and the teeth and the tongue in it; `blink`: the eyes shut.
//! - [`export`]: a character as a GLB for a game engine.
//! - [`tattoo`]: drawings, letters and pictures inked on the skin.
//! - [`clips`]: animations from a GLB with Mixamo bone names, retargeted as they play.
//!
//! Metres, +Y up, facing +Z (its left is +X), the soles at Y 0.

pub mod aged;
mod blink;
mod barber;
mod beard;
pub mod mouth;
pub mod body;
pub mod bodies;
mod brows;
pub mod clips;
pub mod comb;
pub mod contact;
pub mod creases;
pub mod data;
pub mod doc;
pub mod export;
mod eyes;
pub mod face;
pub mod fabric;
mod drape;
mod groom;
mod grown;
mod growths;
pub mod gear;
pub mod hats;
mod gait;
mod wet;
mod hairdo;
pub mod handles;
mod joints;
pub mod kinds;
pub mod likeness;
mod locks;
pub mod moods;
pub mod people;
mod paint;
mod painting;
mod muscles;
mod natural;
mod neck;
mod settle;
mod sheet;
mod skin;
mod stitch;
mod swing;
mod tailor;
pub mod tattoo;
mod ears;
mod tint;
mod toon;
mod under;
pub mod wear;
mod whole;
pub mod world_look;
pub mod wound;

/// Where each drawn vertex of the body is in its skin's picture.
pub fn skin_uv() -> &'static [wundur_render::glam::Vec2] {
    sheet::uv()
}

pub use blink::NAME as BLINK;
pub use body::Human;
pub use clips::Clips;
pub use handles::{HANDLES, Handle};
pub use tattoo::Tattoo;
pub use doc::{CharacterDoc, Color, Cut, Fabric, Finish, Fit, Front, GOOGLES, Neck, Pattern, SLIDERS, SLOTS, STYLES, Settings, Slider, TEETH, Wear, has_fit, is_clothes, is_on_head, is_under, own_colors};
