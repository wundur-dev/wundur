//! Voxel models for game assets: a box of voxels coloured from a palette, split into parts
//! with pivots, with named points ([`model`]); edits made of shapes ([`edit`]); and export to
//! GLB as block sheets, large quads with the voxels' colours in a texture ([`sheets`],
//! [`glb`]). No UI: Wundur's agent tools and, later, its editor tab work through this.

pub mod edit;
pub mod glb;
pub mod model;
pub mod paint;
pub mod palette;
pub mod sheets;

pub use model::{Kind, Material, Model};
pub use sheets::{Mode, Seams};
