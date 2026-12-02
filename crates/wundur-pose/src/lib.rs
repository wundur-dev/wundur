//! Posing a jointed model with props, for Wundur's pose editor and the agent's pose tools.
//!
//! - [`doc`]: the `.pose.json` file: the model, its props, where hands hold them, and the
//!   stances (named poses).
//! - [`rig`]: a [`Figure`](rig::Figure): the model with its props grafted on, its limbs found
//!   from the node hierarchy (names are hints, never required), and the pieces a person can
//!   pick.
//! - [`solve`]: two-bone reach, fitting a prop to the hands, and pointing a prop.
//!
//! Positions are metres in the model's own frame (its root node at rest), so a voxel model's
//! GLB and any other GLB read the same way. A prop's hold points are in the prop's frame.

pub mod doc;
pub mod rig;
pub mod solve;

pub use doc::{Hand, Hold, Place, PoseDoc, PropDoc, Stance};
pub use rig::{Figure, Limb, LimbKind, Piece, PieceKind, Posed};
pub use wundur_render::glam;
